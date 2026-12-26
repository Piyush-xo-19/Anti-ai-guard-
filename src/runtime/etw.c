/* Windows event tracing for etw.rs. This file only moves events and counters; etw.rs
 * decides what they mean. Of a start it reads the program path, never a command line. */
#define WIN32_LEAN_AND_MEAN
#ifndef _WIN32_WINNT
#define _WIN32_WINNT 0x0A00
#endif
#include <windows.h>
#include <evntrace.h>
#include <evntcons.h>
#include <tdh.h>
#include <limits.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

/* Some bundled MinGW headers omit this documented filter type. */
#ifndef EVENT_FILTER_TYPE_EVENT_ID
#define EVENT_FILTER_TYPE_EVENT_ID 0x80000200UL
#endif

#define NAME_UNITS 128
#define PATH_UNITS 32768

/* kind is the event ID, 1 for a start and 2 for a stop, or 0 if the event could not be
 * read. session and image belong to a start; units is 0 when there is no image. */
typedef void (*guard_etw_fn)(void *context, int kind, uint32_t pid, uint64_t created,
                             int64_t stamp, uint32_t session, const uint16_t *image,
                             uint32_t units);

/* Loaded at run time: not every toolchain has an import library for tdh.dll. */
typedef ULONG(WINAPI *size_fn)(PEVENT_RECORD, ULONG, PTDH_CONTEXT, ULONG,
                               PPROPERTY_DATA_DESCRIPTOR, ULONG *);
typedef ULONG(WINAPI *property_fn)(PEVENT_RECORD, ULONG, PTDH_CONTEXT, ULONG,
                                   PPROPERTY_DATA_DESCRIPTOR, ULONG, PBYTE);

typedef struct {
    EVENT_TRACE_PROPERTIES properties;
    wchar_t name[NAME_UNITS];
} trace_buffer;

typedef struct {
    TRACEHANDLE controller;
    TRACEHANDLE consumer;
    guard_etw_fn fn;
    void *context;
    HMODULE tdh;
    size_fn property_size;
    property_fn property;
    wchar_t name[NAME_UNITS];
    uint16_t image[PATH_UNITS];
} guard_etw;

/* Microsoft-Windows-Kernel-Process */
static const GUID provider = {
    0x22fb2cd6, 0x0e7b, 0x422b, {0xa0, 0xc7, 0x2f, 0xad, 0x1f, 0xd0, 0xe7, 0x16}};

/* The size of the value read, or 0. */
static ULONG read_property(guard_etw *etw, PEVENT_RECORD record, const wchar_t *name,
                           void *value, ULONG room)
{
    PROPERTY_DATA_DESCRIPTOR property = {0};
    ULONG size = 0;
    property.PropertyName = (ULONGLONG)(ULONG_PTR)name;
    property.ArrayIndex = ULONG_MAX;
    if (etw->property_size(record, 0, NULL, 1, &property, &size) != ERROR_SUCCESS ||
        size == 0 || size > room ||
        etw->property(record, 0, NULL, 1, &property, size, value) != ERROR_SUCCESS)
        return 0;
    return size;
}

static void WINAPI receive(PEVENT_RECORD record)
{
    guard_etw *etw = record->UserContext;
    USHORT id = record->EventHeader.EventDescriptor.Id;
    uint32_t pid = 0, session = 0;
    uint64_t created = 0;
    ULONG units = 0;
    int ok;

    /* ETW can send its own headers alongside the provider's events. */
    if (memcmp(&record->EventHeader.ProviderId, &provider, sizeof(provider)) != 0 ||
        (id != 1 && id != 2))
        return;
    ok = read_property(etw, record, L"ProcessID", &pid, sizeof(pid)) == sizeof(pid) &&
         read_property(etw, record, L"CreateTime", &created, sizeof(created)) == sizeof(created);
    if (ok && id == 1) {
        ok = read_property(etw, record, L"SessionID", &session, sizeof(session)) == sizeof(session);
        units = read_property(etw, record, L"ImageName", etw->image, sizeof(etw->image)) / 2;
        while (units > 0 && etw->image[units - 1] == 0)
            units--;
    }
    etw->fn(etw->context, ok ? id : 0, pid, created, record->EventHeader.TimeStamp.QuadPart,
            session, etw->image, units);
}

static void init(trace_buffer *buffer)
{
    memset(buffer, 0, sizeof(*buffer));
    buffer->properties.Wnode.BufferSize = sizeof(*buffer);
    buffer->properties.Wnode.ClientContext = 1;
    buffer->properties.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
    buffer->properties.LoggerNameOffset = offsetof(trace_buffer, name);
    buffer->properties.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
    buffer->properties.BufferSize = 16; /* KB */
    buffer->properties.MinimumBuffers = 4;
    buffer->properties.MaximumBuffers = 64;
    buffer->properties.FlushTimer = 1; /* seconds */
}

static ULONG control(guard_etw *etw, ULONG code, uint32_t *events_lost, uint32_t *buffers_lost)
{
    trace_buffer buffer;
    ULONG status;
    init(&buffer);
    status = ControlTraceW(etw->controller, NULL, &buffer.properties, code);
    *events_lost = buffer.properties.EventsLost;
    *buffers_lost = buffer.properties.RealTimeBuffersLost;
    return status;
}

static ULONG enable(TRACEHANDLE controller)
{
    struct {
        BOOLEAN filter_in;
        UCHAR reserved;
        USHORT count;
        USHORT events[2];
    } filter = {TRUE, 0, 2, {1, 2}};
    EVENT_FILTER_DESCRIPTOR descriptor = {0};
    ENABLE_TRACE_PARAMETERS parameters = {0};
    descriptor.Ptr = (ULONGLONG)(ULONG_PTR)&filter;
    descriptor.Size = sizeof(filter);
    descriptor.Type = EVENT_FILTER_TYPE_EVENT_ID;
    parameters.Version = ENABLE_TRACE_PARAMETERS_VERSION_2;
    parameters.EnableFilterDesc = &descriptor;
    parameters.FilterDescCount = 1;
    /* 0x10 is the process keyword. */
    return EnableTraceEx2(controller, &provider, EVENT_CONTROL_CODE_ENABLE_PROVIDER,
                          TRACE_LEVEL_INFORMATION, 0x10, 0, 1000, &parameters);
}

void guard_etw_free(void *handle)
{
    guard_etw *etw = handle;
    if (etw->tdh)
        FreeLibrary(etw->tdh);
    free(etw);
}

/* Starts a session and opens it for reading. Returns a Windows error code. */
uint32_t guard_etw_open(const uint16_t *name, guard_etw_fn fn, void *context, void **handle)
{
    EVENT_TRACE_LOGFILEW log;
    trace_buffer buffer;
    uint32_t events_lost, buffers_lost;
    size_t units = wcslen((const wchar_t *)name);
    ULONG status;
    guard_etw *etw = calloc(1, sizeof(*etw));
    if (!etw)
        return ERROR_OUTOFMEMORY;
    if (units >= NAME_UNITS) {
        free(etw);
        return ERROR_INVALID_PARAMETER;
    }
    memcpy(etw->name, name, units * sizeof(wchar_t));
    etw->fn = fn;
    etw->context = context;
    etw->tdh = LoadLibraryExW(L"tdh.dll", NULL, LOAD_LIBRARY_SEARCH_SYSTEM32);
    if (etw->tdh) {
        etw->property_size = (size_fn)(void *)GetProcAddress(etw->tdh, "TdhGetPropertySize");
        etw->property = (property_fn)(void *)GetProcAddress(etw->tdh, "TdhGetProperty");
    }
    if (!etw->property_size || !etw->property) {
        guard_etw_free(etw);
        return ERROR_PROC_NOT_FOUND;
    }

    init(&buffer);
    status = StartTraceW(&etw->controller, etw->name, &buffer.properties);
    if (status == ERROR_ALREADY_EXISTS) {
        /* Left by a run that did not stop cleanly, or held by a second monitor, which
         * then sees its session end. Only one may watch. */
        init(&buffer);
        ControlTraceW(0, etw->name, &buffer.properties, EVENT_TRACE_CONTROL_STOP);
        init(&buffer);
        status = StartTraceW(&etw->controller, etw->name, &buffer.properties);
    }
    if (status != ERROR_SUCCESS) {
        guard_etw_free(etw);
        return status;
    }

    memset(&log, 0, sizeof(log));
    log.LoggerName = etw->name;
    log.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
    log.EventRecordCallback = receive;
    log.Context = etw;
    etw->consumer = OpenTraceW(&log);
    if (etw->consumer == INVALID_PROCESSTRACE_HANDLE) {
        status = GetLastError();
    } else {
        status = enable(etw->controller);
        if (status != ERROR_SUCCESS)
            CloseTrace(etw->consumer);
    }
    if (status != ERROR_SUCCESS) {
        control(etw, EVENT_TRACE_CONTROL_STOP, &events_lost, &buffers_lost);
        guard_etw_free(etw);
        return status;
    }
    *handle = etw;
    return ERROR_SUCCESS;
}

/* Delivers events until the session stops or the handle is closed. */
uint32_t guard_etw_run(void *handle)
{
    return ProcessTrace(&((guard_etw *)handle)->consumer, 1, NULL, NULL);
}

uint32_t guard_etw_lost(void *handle, uint32_t *events_lost, uint32_t *buffers_lost)
{
    return control(handle, EVENT_TRACE_CONTROL_QUERY, events_lost, buffers_lost);
}

uint32_t guard_etw_stop(void *handle, uint32_t *events_lost, uint32_t *buffers_lost)
{
    return control(handle, EVENT_TRACE_CONTROL_STOP, events_lost, buffers_lost);
}

void guard_etw_close(void *handle)
{
    CloseTrace(((guard_etw *)handle)->consumer);
}
