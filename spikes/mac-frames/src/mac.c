// One process pair per case. Only the host allocates buffers. The child
// receives send rights in response to a one-shot, PID-checked request.
#include <CoreVideo/CoreVideo.h>
#include <IOSurface/IOSurface.h>
#include <bsm/libbsm.h>
#include <mach/mach.h>
#include <sandbox.h>
#include <servers/bootstrap.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#define CHECK(expr) do { int status_ = (expr); if (status_) { \
    fprintf(stderr, "%s: %d\n", #expr, status_); abort(); } } while (0)

typedef struct {
    mach_msg_header_t header;
    mach_msg_body_t body;
    mach_msg_port_descriptor_t ports[3];
} Ring;

static mach_port_t receive_port(void) {
    mach_port_t port;
    CHECK(mach_port_allocate(mach_task_self(), MACH_PORT_RIGHT_RECEIVE, &port));
    return port;
}

mach_port_t check_in(char *name) {
    mach_port_t port;
    int status = bootstrap_check_in(bootstrap_port, name, &port);
    fprintf(stderr, "bootstrap_check_in %s: %d\n", name, status);
    if (status) {
        port = receive_port();
        CHECK(mach_port_insert_right(mach_task_self(), port, port, MACH_MSG_TYPE_MAKE_SEND));
        CHECK(bootstrap_register(bootstrap_port, name, port));
        fprintf(stderr, "used bootstrap_register\n");
    }
    return port;
}

CVPixelBufferRef make_buffer(int width, int height) {
    CFDictionaryRef empty = CFDictionaryCreate(NULL, NULL, NULL, 0, &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
    const void *keys[] = { kCVPixelBufferIOSurfacePropertiesKey, kCVPixelBufferMetalCompatibilityKey };
    const void *values[] = { empty, kCFBooleanTrue };
    CFDictionaryRef attrs = CFDictionaryCreate(NULL, keys, values, 2,
        &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
    CVPixelBufferRef buffer;
    CHECK(CVPixelBufferCreate(NULL, width, height, kCVPixelFormatType_32BGRA, attrs, &buffer));
    CFRelease(attrs);
    CFRelease(empty);
    return buffer;
}

void hand_over(mach_port_t port, pid_t child, CVPixelBufferRef buffers[3]) {
    struct {
        mach_msg_header_t header;
        mach_msg_audit_trailer_t trailer;
    } request = {0};
    CHECK(mach_msg(&request.header, MACH_RCV_MSG | MACH_RCV_TIMEOUT |
        MACH_RCV_TRAILER_ELEMENTS(MACH_RCV_TRAILER_AUDIT), 0, sizeof(request), port, 5000, 0));
    if (request.header.msgh_size != sizeof(mach_msg_header_t) ||
        request.trailer.msgh_trailer_size < sizeof(request.trailer) ||
        audit_token_to_pid(request.trailer.msgh_audit) != child) abort();
    Ring ring = {0};
    ring.header.msgh_bits = MACH_MSGH_BITS_COMPLEX | MACH_MSGH_BITS(MACH_MSG_TYPE_MOVE_SEND_ONCE, 0);
    ring.header.msgh_remote_port = request.header.msgh_remote_port;
    ring.body.msgh_descriptor_count = 3;
    for (int i = 0; i < 3; ++i) {
        mach_port_t send = IOSurfaceCreateMachPort(CVPixelBufferGetIOSurface(buffers[i]));
        if (!send) abort();
        ring.ports[i].name = send;
        ring.ports[i].disposition = MACH_MSG_TYPE_MOVE_SEND;
        ring.ports[i].type = MACH_MSG_PORT_DESCRIPTOR;
    }
    CHECK(mach_msg(&ring.header, MACH_SEND_MSG | MACH_SEND_TIMEOUT, sizeof(ring), 0, 0, 5000, 0));
    CHECK(mach_port_destroy(mach_task_self(), port));
}

static IOSurfaceRef surfaces[3];

void connect_ring(char *name) {
    mach_port_t service, reply = receive_port();
    CHECK(bootstrap_look_up(bootstrap_port, name, &service));
    mach_msg_header_t msg = {
        .msgh_bits = MACH_MSGH_BITS(MACH_MSG_TYPE_MOVE_SEND, MACH_MSG_TYPE_MAKE_SEND_ONCE),
        .msgh_remote_port = service, .msgh_local_port = reply
    };
    CHECK(mach_msg(&msg, MACH_SEND_MSG | MACH_SEND_TIMEOUT, sizeof(msg), 0, 0, 5000, 0));
    struct { Ring ring; mach_msg_max_trailer_t trailer; } response = {0};
    CHECK(mach_msg(&response.ring.header, MACH_RCV_MSG | MACH_RCV_TIMEOUT, 0,
                   sizeof(response), reply, 5000, 0));
    if (response.ring.body.msgh_descriptor_count != 3) abort();
    for (int i = 0; i < 3; ++i) {
        mach_port_t port = response.ring.ports[i].name;
        surfaces[i] = IOSurfaceLookupFromMachPort(port);
        if (!surfaces[i]) abort();
        CHECK(mach_port_deallocate(mach_task_self(), port));
    }
    CHECK(mach_port_destroy(mach_task_self(), reply));
}

void fill_surface(unsigned slot, const unsigned char *src, size_t row, size_t height) {
    if (slot >= 3) abort();
    IOSurfaceRef surface = surfaces[slot];
    if (IOSurfaceGetWidth(surface) * 4 != row || IOSurfaceGetHeight(surface) != height ||
        IOSurfaceGetPixelFormat(surface) != kCVPixelFormatType_32BGRA) abort();
    CHECK(IOSurfaceLock(surface, 0, NULL));
    unsigned char *dst = IOSurfaceGetBaseAddress(surface);
    size_t stride = IOSurfaceGetBytesPerRow(surface);
    for (size_t y = 0; y < height; y++) memcpy(dst + y * stride, src + y * row, row);
    CHECK(IOSurfaceUnlock(surface, 0, NULL));
}

void release_ring(void) {
    for (int i = 0; i < 3; ++i) CFRelease(surfaces[i]);
}

// Apply before the first mmap. No file or ipc-posix-shm allows.
void restrict_probe(void) {
    CHECK(sandbox_init("(version 1)(deny default)", 0, NULL));
}


unsigned char first_byte(CVPixelBufferRef buffer) {
    CHECK(CVPixelBufferLockBaseAddress(buffer, kCVPixelBufferLock_ReadOnly));
    unsigned char value = *(unsigned char *)CVPixelBufferGetBaseAddress(buffer);
    CHECK(CVPixelBufferUnlockBaseAddress(buffer, kCVPixelBufferLock_ReadOnly));
    return value;
}

// The session's background timer coalescing can stretch a 60 ms sleep to
// 130 ms. A one-shot critical timer avoids counting that as transport loss.
#include <sys/event.h>
#include <errno.h>
void wait_ns(uint64_t ns) {
    int queue = kqueue();
    if (queue < 0) abort();
    struct kevent change, event;
    EV_SET(&change, 1, EVFILT_TIMER, EV_ADD | EV_ONESHOT, NOTE_NSECONDS | NOTE_CRITICAL, ns, NULL);
    CHECK(kevent(queue, &change, 1, NULL, 0, NULL));
    int n;
    do {
        n = kevent(queue, NULL, 0, &event, 1, NULL);
    } while (n < 0 && errno == EINTR);
    if (n != 1 || event.flags & EV_ERROR) abort();
    close(queue);
}
