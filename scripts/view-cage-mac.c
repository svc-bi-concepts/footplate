// Synthetic view for test-view-cage-mac.py. The host supplies its own
// pw_dir and an unused loopback endpoint in the first request.
#include <IOKit/IOKitLib.h>
#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <servers/bootstrap.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static int refused(const char *path) {
    int fd = open(path, O_RDONLY);
    if (fd >= 0) close(fd);
    return fd < 0 && errno == EPERM;
}

static int lookup(const char *name) {
    mach_port_t port;
    return bootstrap_look_up(bootstrap_port, name, &port) != KERN_SUCCESS;
}

int main(void) {
    char home[PATH_MAX], library[PATH_MAX];
    int port, inherited;
    if (scanf("%d %d ", &port, &inherited) != 2 || !fgets(home, sizeof(home), stdin)) return 1;
    if (fcntl(inherited, F_GETFD) != -1 || errno != EBADF) return 6;
    home[strcspn(home, "\n")] = 0;
    snprintf(library, sizeof(library), "%s/Library", home);
    const char *scratch = getenv("HOME");
    if (!scratch || !getenv("TMPDIR") || strcmp(scratch, getenv("TMPDIR")) ||
        !getenv("PATH") || strcmp(getenv("PATH"), "/usr/bin:/bin") ||
        getenv("CAGE_MARKER") || getenv("FOOTPLATE_CAGE_STATUS")) return 2;
    int dir = open(scratch, O_RDONLY);
    if (dir < 0) return 3;
    int file = openat(dir, "probe", O_CREAT | O_EXCL | O_WRONLY, 0600);
    if (file < 0) return 4;
    close(file);
    close(dir);
    printf("scratch %s\n", scratch);

    struct sockaddr_in address = { .sin_family = AF_INET, .sin_port = htons(port),
        .sin_addr.s_addr = htonl(INADDR_LOOPBACK) };
    int sock = socket(AF_INET, SOCK_STREAM, 0);
    int network = sock >= 0 && connect(sock, (struct sockaddr *)&address, sizeof(address)) < 0 && errno == EPERM;
    printf("network=%d home=%d library=%d pasteboard=%d windowserver=%d\n",
        network, refused(home), refused(library), lookup("com.apple.pasteboard.1"),
        lookup("com.apple.windowserver.active"));

    io_service_t gpu = IOServiceGetMatchingService(kIOMainPortDefault, IOServiceMatching("IOAccelerator"));
    if (!gpu) return 5;
    io_connect_t client;
    // Connection type used by MTLCreateSystemDefaultDevice on this M4.
    // Require a real open on GPU and a permission denial on CPU. An
    // unsupported connection type proves neither.
    kern_return_t result = IOServiceOpen(gpu, mach_task_self(), 0x100005, &client);
    if (result != KERN_SUCCESS && result != kIOReturnNotPermitted) return 7;
    printf("gpu=%s\n", result == KERN_SUCCESS ? "open" : "denied");
    if (result == KERN_SUCCESS) IOServiceClose(client);
    IOObjectRelease(gpu);
    return 0;
}
