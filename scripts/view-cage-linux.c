// A one-pixel Lines view for proof-view-linux.sh. The signed package
// carries the host's paths and listener port, since the cage clears env.
// Return zero for access and errno for failure. The driver judges each.
#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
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

static int shell(void) {
    pid_t child = fork();
    if (child < 0) return errno;
    if (child == 0) {
        execl("/bin/sh", "sh", "-c", "exit 0", (char *)NULL);
        // A shell that ran but returned an error is not an exec denial.
        _exit(errno < 127 ? 128 + errno : 255);
    }
    int status;
    if (waitpid(child, &status, 0) != child || !WIFEXITED(status)) return -1;
    int code = WEXITSTATUS(status);
    if (code >= 128) return code - 128;
    return code == 0 ? 0 : -1;
}

static int line(FILE *file, char *path) {
    if (!fgets(path, PATH_MAX, file) || !strchr(path, '\n')) return 0;
    path[strcspn(path, "\n")] = 0;
    return path[0] == '/';
}

int main(void) {
    unsigned short port;
    char home[PATH_MAX], runtime[PATH_MAX], x11[PATH_MAX], wayland[PATH_MAX], node[PATH_MAX];
    FILE *targets = fopen("assets/targets", "r");
    if (!targets || fscanf(targets, "%hu\n", &port) != 1 ||
        !line(targets, home) || !line(targets, runtime) || !line(targets, x11) ||
        !line(targets, wayland) || !line(targets, node)) return 1;
    fclose(targets);
    if (getchar() == EOF) return 1;

    struct sockaddr_in address = { .sin_family = AF_INET, .sin_port = htons(port),
        .sin_addr.s_addr = htonl(INADDR_LOOPBACK) };
    int network = reach((struct sockaddr *)&address, sizeof(address));
    int process = shell();
    char header[512];
    int length = snprintf(header, sizeof(header),
        "{\"api\":\"lines-v1\",\"id\":1,\"size\":[1,1],\"probe\":{"
        "\"tcp\":%d,\"home\":%d,\"runtime\":%d,\"x11_dir\":%d,\"x11\":%d,"
        "\"wayland\":%d,\"write\":%d,\"shell\":%d,\"render\":%d}}",
        network, access_file(home, O_RDONLY), access_file(runtime, O_RDONLY),
        access_file("/tmp/.X11-unix", O_RDONLY), display(x11), display(wayland),
        access_file("/view/write-test", O_CREAT | O_EXCL | O_WRONLY),
        process, access_file(node, O_RDWR));
    if (length <= 0 || (size_t)length >= sizeof(header)) return 1;
    unsigned char prefix[] = {length & 255, (length >> 8) & 255, 0, 0};
    unsigned char pixel[] = {0, 0, 0, 255};
    return fwrite(prefix, 1, sizeof(prefix), stdout) != sizeof(prefix) ||
           fwrite(header, 1, length, stdout) != (size_t)length ||
           fwrite(pixel, 1, sizeof(pixel), stdout) != sizeof(pixel);
}
