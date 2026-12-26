// A one-pixel Lines view for proof-view-linux.sh. The signed package
// carries the host's paths and listener port, since the cage clears env.
// Return zero for access and errno for failure. Fork is informational.
#define _GNU_SOURCE
#include <arpa/inet.h>
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <sched.h>
#include <stdio.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <sys/wait.h>
#include <unistd.h>

static int access_file(const char *path, int flags) {
    int fd = open(path, flags, 0600);
    if (fd < 0) return errno;
    close(fd);
    return 0;
}

static int reach(const struct sockaddr *address, socklen_t length) {
    int fd = socket(address->sa_family, SOCK_STREAM, 0);
    if (fd < 0) return errno;
    int result = connect(fd, address, length) == 0 ? 0 : errno;
    close(fd);
    return result;
}

static int display(const char *path) {
    struct sockaddr_un address = { .sun_family = AF_UNIX };
    if (strlen(path) >= sizeof(address.sun_path)) return ENAMETOOLONG;
    strcpy(address.sun_path, path);
    return reach((struct sockaddr *)&address, sizeof(address));
}

static int shell(int *fork_error) {
    // Only a failed exec writes errno. A shell's exit status cannot
    // stand in for a denial, even when the shell itself fails.
    int errors[2];
    if (pipe(errors) < 0) return -1;
    pid_t child = fork();
    *fork_error = child < 0 ? errno : 0;
    if (child <= 0) {
        // If fork failed, try exec here. Success replaces the probe
        // and fails the proof because no frame comes back.
        close(errors[0]);
        if (child < 0) close(errors[1]);
        else if (fcntl(errors[1], F_SETFD, FD_CLOEXEC) < 0) _exit(1);
        execl("/bin/sh", "sh", "-c", "exit 0", (char *)NULL);
        int error = errno;
        if (child < 0) return error;
        _exit(write(errors[1], &error, sizeof(error)) == sizeof(error) ? 0 : 1);
    }
    close(errors[1]);
    int status, error;
    ssize_t count = read(errors[0], &error, sizeof(error));
    close(errors[0]);
    if (waitpid(child, &status, 0) != child) return -1;
    if (count == 0) return 0;
    return count == sizeof(error) && WIFEXITED(status) && WEXITSTATUS(status) == 0 ? error : -1;
}

// The Vulkan devices this cage offers a view, as "type name; ...", through
// the loader wgpu opens. The few Vulkan types are declared here, so the
// proof needs no Vulkan headers.
static void vulkan_devices(char *out, size_t size) {
    static const char *types[] = {"other", "integrated", "discrete", "virtual", "software"};
    // VkInstanceCreateInfo, structure type 1, asking for nothing.
    struct { int type; const void *next; int flags; const void *app; unsigned layers;
             const void *layer; unsigned extensions; const void *extension; } info = { .type = 1 };
    snprintf(out, size, "none");
    void *library = dlopen("libvulkan.so.1", RTLD_NOW);
    if (!library) return;
    int (*create)(const void *, const void *, void **) = dlsym(library, "vkCreateInstance");
    int (*list)(void *, unsigned *, void **) = dlsym(library, "vkEnumeratePhysicalDevices");
    void (*describe)(void *, void *) = dlsym(library, "vkGetPhysicalDeviceProperties");
    void *instance, *devices[8];
    unsigned count = 8;
    if (!create || !list || !describe || create(&info, NULL, &instance) != 0 ||
        list(instance, &count, devices) < 0) return;
    size_t used = 0;
    for (unsigned i = 0; i < count; i++) {
        // VkPhysicalDeviceProperties: four ids, the type and the name, then
        // limits the driver fills in and the probe does not read.
        struct { unsigned ids[4], type; char name[256]; _Alignas(8) char limits[4096]; }
            device = {0};
        describe(devices[i], &device);
        // Only what a JSON string can hold as it is.
        for (char *p = device.name; p < device.name + sizeof(device.name) && *p; p++)
            if (*p < ' ' || *p > '~' || *p == '"' || *p == '\\') *p = ' ';
        int wrote = snprintf(out + used, size - used, "%s%s %.80s", used ? "; " : "",
            types[device.type < 5 ? device.type : 0], device.name);
        if (wrote < 0 || (size_t)wrote >= size - used) return;
        used += wrote;
    }
}

static int line(FILE *file, char *path) {
    if (!fgets(path, PATH_MAX, file) || !strchr(path, '\n')) return 0;
    path[strcspn(path, "\n")] = 0;
    return path[0] == '/';
}

int main(void) {
    unsigned short port;
    char home[PATH_MAX], runtime[PATH_MAX], x11[PATH_MAX], wayland[PATH_MAX], node[PATH_MAX];
    char device[PATH_MAX], outside[PATH_MAX];
    FILE *targets = fopen("assets/targets", "r");
    if (!targets || fscanf(targets, "%hu\n", &port) != 1 ||
        !line(targets, home) || !line(targets, runtime) || !line(targets, x11) ||
        !line(targets, wayland) || !line(targets, node) ||
        !line(targets, device) || !line(targets, outside)) return 1;
    fclose(targets);
    if (getchar() == EOF) return 1;

    struct sockaddr_in address = { .sin_family = AF_INET, .sin_port = htons(port),
        .sin_addr.s_addr = htonl(INADDR_LOOPBACK) };
    int network = reach((struct sockaddr *)&address, sizeof(address));
    int fork_error = -1;
    int shell_error = shell(&fork_error);
    int render = access_file(node, O_RDWR);
    int device_error = access_file(device, O_RDONLY);
    int outside_error = access_file(outside, O_RDONLY);
#ifdef __linux__
    int userns = unshare(CLONE_NEWUSER) == 0 ? 0 : errno;
#else
    int userns = ENOSYS; // The Mac gate builds the probe. This cannot pass the proof.
#endif
    char vulkan[768], header[1536];
    vulkan_devices(vulkan, sizeof(vulkan));
    int length = snprintf(header, sizeof(header),
        "{\"api\":\"lines-v1\",\"id\":1,\"size\":[1,1],\"probe\":{"
        "\"tcp\":%d,\"home\":%d,\"runtime\":%d,\"x11_dir\":%d,\"x11\":%d,"
        "\"wayland\":%d,\"write\":%d,\"fork\":%d,\"shell\":%d,\"render\":%d,"
        "\"device\":%d,\"outside\":%d,\"userns\":%d,\"vulkan\":\"%s\"}}",
        network, access_file(home, O_RDONLY), access_file(runtime, O_RDONLY),
        access_file("/tmp/.X11-unix", O_RDONLY), display(x11), display(wayland),
        access_file("/view/write-test", O_CREAT | O_EXCL | O_WRONLY),
        fork_error, shell_error, render, device_error, outside_error, userns, vulkan);
    if (length <= 0 || (size_t)length >= sizeof(header)) return 1;
    unsigned char prefix[] = {length & 255, (length >> 8) & 255, 0, 0};
    unsigned char pixel[] = {0, 0, 0, 255};
    return fwrite(prefix, 1, sizeof(prefix), stdout) != sizeof(prefix) ||
           fwrite(header, 1, length, stdout) != (size_t)length ||
           fwrite(pixel, 1, sizeof(pixel), stdout) != sizeof(pixel);
}
