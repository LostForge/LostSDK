// Compile-only checks against ps4-homebrew-dev/sdk v0.11 public headers.
// The CRT declares main and sceKernelDebugOutText outside these headers.
#include <sys/types.h>
#include <sys/socket.h>
#include <netinet/in.h>
#include <errno.h>
#include <fcntl.h>
#include <stddef.h>
#include <stdlib.h>
#include <unistd.h>

#define CHECK(expr) _Static_assert((expr), #expr)
#define SAME(a, b) __builtin_types_compatible_p(a, b)
#define SIG(fn, ret, ...) CHECK(SAME(__typeof__(&(fn)), ret (*)(__VA_ARGS__)))
CHECK(EEXIST == 17);

CHECK(__ORBIS__ && __BYTE_ORDER__ == __ORDER_LITTLE_ENDIAN__);
CHECK(__CHAR_BIT__ == 8 && (char)-1 < 0 && sizeof(int) == 4);
CHECK(sizeof(void *) == 8 && sizeof(long) == 8 && _Alignof(void *) == 8);
CHECK(SAME(size_t, unsigned long) && SAME(ssize_t, long));
CHECK(SAME(useconds_t, unsigned int) && SAME(socklen_t, unsigned int));
CHECK(SAME(mode_t, unsigned short) && SAME(__typeof__(+(mode_t)0), int));
CHECK(SAME(__typeof__(errno), int) && EINTR == 4);
CHECK(O_RDONLY == 0 && O_WRONLY == 1 && O_CREAT == 0x200 && O_TRUNC == 0x400);
CHECK(O_EXCL == 0x800);

SIG(abort, void, void);
SIG(__error, int *, void);
SIG(posix_memalign, int, void **, size_t, size_t);
SIG(free, void, void *);
SIG(usleep, int, useconds_t);
SIG(open, int, const char *, int, ...);
SIG(read, ssize_t, int, void *, size_t);
SIG(write, ssize_t, int, const void *, size_t);
SIG(close, int, int);
SIG(unlink, int, const char *);

CHECK(AF_INET == 2 && SOCK_DGRAM == 2 && MSG_DONTWAIT == 0x80);
CHECK(EWOULDBLOCK == 35 && EAFNOSUPPORT == 47);
CHECK(SAME(sa_family_t, unsigned char) && SAME(in_port_t, unsigned short));
CHECK(SAME(in_addr_t, unsigned int) && sizeof(struct in_addr) == 4);
CHECK(sizeof(struct sockaddr_in) == 16 && _Alignof(struct sockaddr_in) == 4);
CHECK(offsetof(struct sockaddr_in, sin_len) == 0 && offsetof(struct sockaddr_in, sin_family) == 1);
CHECK(offsetof(struct sockaddr_in, sin_port) == 2 && offsetof(struct sockaddr_in, sin_addr) == 4);
CHECK(offsetof(struct sockaddr_in, sin_zero) == 8);

SIG(socket, int, int, int, int);
SIG(bind, int, int, const struct sockaddr *, socklen_t);
SIG(getsockname, int, int, struct sockaddr *, socklen_t *);
SIG(sendto, ssize_t, int, const void *, size_t, int, const struct sockaddr *, socklen_t);
SIG(recvfrom, ssize_t, int, void *, size_t, int, struct sockaddr *, socklen_t *);
