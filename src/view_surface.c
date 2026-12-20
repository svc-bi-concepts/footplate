// Mach descriptor bitfields and the audit trailer use the SDK's layout.
// Only the host creates buffers. A lookup must come from the caged child.
#include <CoreVideo/CoreVideo.h>
#include <IOSurface/IOSurface.h>
#include <bsm/libbsm.h>
#include <mach/mach.h>
#include <servers/bootstrap.h>
#include <stdbool.h>
#include <string.h>

enum { slots = 3, timeout_ms = 5000 };

mach_port_t lines_check_in(const char *name) {
    name_t service;
    mach_port_t port;
    if (strlcpy(service, name, sizeof(service)) >= sizeof(service) ||
        bootstrap_check_in(bootstrap_port, service, &port) != KERN_SUCCESS)
        return MACH_PORT_NULL;
    return port;
}

void lines_close(mach_port_t port) {
    mach_port_mod_refs(mach_task_self(), port, MACH_PORT_RIGHT_RECEIVE, -1);
}

CVPixelBufferRef lines_buffer(unsigned width, unsigned height) {
    // An empty IOSurface properties dictionary asks CoreVideo to allocate
    // a private surface with its preferred stride for this device. It
    // adds properties, so even the empty dictionary needs CF callbacks.
    CFDictionaryRef empty = CFDictionaryCreate(NULL, NULL, NULL, 0,
        &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
    if (!empty) return NULL;
    const void *keys[] = { kCVPixelBufferIOSurfacePropertiesKey,
                           kCVPixelBufferMetalCompatibilityKey };
    const void *values[] = { empty, kCFBooleanTrue };
    CFDictionaryRef attrs = CFDictionaryCreate(NULL, keys, values, 2,
        &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
    CFRelease(empty);
    if (!attrs) return NULL;
    CVPixelBufferRef buffer = NULL;
    CVReturn status = CVPixelBufferCreate(NULL, width, height,
        kCVPixelFormatType_32BGRA, attrs, &buffer);
    CFRelease(attrs);
    if (status != kCVReturnSuccess) return NULL;
    if (!CVPixelBufferGetIOSurface(buffer)) {
        CFRelease(buffer);
        return NULL;
    }
    return buffer;
}

bool lines_send(mach_port_t port, pid_t child, CVPixelBufferRef const *buffers, size_t count) {
    if (count != slots) return false;
    struct {
        mach_msg_header_t header;
        mach_msg_audit_trailer_t trailer;
    } request = {0};
    mach_msg_header_t *h = &request.header;
    if (mach_msg(h, MACH_RCV_MSG | MACH_RCV_TIMEOUT |
                 MACH_RCV_TRAILER_ELEMENTS(MACH_RCV_TRAILER_AUDIT),
                 0, sizeof(request), port, timeout_ms, MACH_PORT_NULL) != KERN_SUCCESS)
        return false;

    if (h->msgh_size != sizeof(*h) || (h->msgh_bits & MACH_MSGH_BITS_COMPLEX) ||
        MACH_MSGH_BITS_REMOTE(h->msgh_bits) != MACH_MSG_TYPE_PORT_SEND_ONCE ||
        !MACH_PORT_VALID(h->msgh_remote_port) ||
        request.trailer.msgh_trailer_type != MACH_MSG_TRAILER_FORMAT_0 ||
        request.trailer.msgh_trailer_size < sizeof(request.trailer) ||
        audit_token_to_pid(request.trailer.msgh_audit) != child) {
        mach_msg_destroy(h);
        return false;
    }

    struct {
        mach_msg_header_t header;
        mach_msg_body_t body;
        mach_msg_port_descriptor_t ports[slots];
    } ring = {0};
    ring.header.msgh_bits = MACH_MSGH_BITS_COMPLEX |
        MACH_MSGH_BITS(MACH_MSG_TYPE_MOVE_SEND_ONCE, 0);
    ring.header.msgh_size = sizeof(ring);
    ring.header.msgh_remote_port = h->msgh_remote_port;
    for (int i = 0; i < slots; ++i) {
        mach_port_t send = IOSurfaceCreateMachPort(CVPixelBufferGetIOSurface(buffers[i]));
        if (!MACH_PORT_VALID(send)) {
            mach_msg_destroy(&ring.header);
            return false;
        }
        ring.ports[i].name = send;
        ring.ports[i].disposition = MACH_MSG_TYPE_MOVE_SEND;
        ring.ports[i].type = MACH_MSG_PORT_DESCRIPTOR;
        ring.body.msgh_descriptor_count++;
    }
    // Success consumes the reply right and all three send rights.
    if (mach_msg(&ring.header, MACH_SEND_MSG | MACH_SEND_TIMEOUT, sizeof(ring),
                 0, MACH_PORT_NULL, timeout_ms, MACH_PORT_NULL) != KERN_SUCCESS) {
        mach_msg_destroy(&ring.header);
        return false;
    }
    return true;
}

// Each frame wraps the same backing store without copying. Its private
// attachment returns the slot when the last owner (including Metal) lets
// go. The original buffer in the ring never holds that attachment.
CVPixelBufferRef lines_frame(CVPixelBufferRef source, const void *slot,
                             CFArrayReleaseCallBack release) {
    CVPixelBufferRef frame = NULL;
    if (CVPixelBufferCreateWithIOSurface(NULL, CVPixelBufferGetIOSurface(source),
                                        NULL, &frame) != kCVReturnSuccess)
        return NULL;
    CFArrayCallBacks callbacks = { .release = release };
    CFArrayRef owner = CFArrayCreate(NULL, &slot, 1, &callbacks);
    if (!owner) {
        CFRelease(frame);
        return NULL;
    }
    CVBufferSetAttachment(frame, CFSTR("dev.yardr.footplate.slot"), owner,
                          kCVAttachmentMode_ShouldNotPropagate);
    CFRelease(owner);
    return frame;
}
