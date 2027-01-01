// A connected datagram socket for one pinned Capsule endpoint. No listener.
#include <psp2/net/net.h>
#include <stdint.h>
#include <string.h>

extern int capsule_net_init(void);

int capsule_udp_open(const uint8_t ip[4], uint16_t port) {
    int rc = capsule_net_init();
    if (rc < 0) return rc;
    int fd = sceNetSocket("Capsule", SCE_NET_AF_INET, SCE_NET_SOCK_DGRAM, 0);
    if (fd < 0) return fd;
    SceNetSockaddrIn addr = {0};
    addr.sin_len = sizeof(addr);
    addr.sin_family = SCE_NET_AF_INET;
    addr.sin_port = sceNetHtons(port);
    memcpy(&addr.sin_addr, ip, 4);
    rc = sceNetConnect(fd, (const SceNetSockaddr *)&addr, sizeof(addr));
    if (rc >= 0) {
        int nonblocking = 1;
        rc = sceNetSetsockopt(fd, SCE_NET_SOL_SOCKET, SCE_NET_SO_NBIO, &nonblocking, sizeof(nonblocking));
    }
    if (rc >= 0) return fd;
    sceNetSocketClose(fd);
    return rc;
}

void capsule_udp_close(int fd) { sceNetSocketClose(fd); }
int capsule_udp_send(int fd, const uint8_t *data, unsigned len) {
    return sceNetSend(fd, data, len, 0);
}
int capsule_udp_receive(int fd, uint8_t *data, unsigned len) {
    int n = sceNetRecv(fd, data, len, SCE_NET_MSG_DONTWAIT);
    if (n == (int)SCE_NET_ERROR_EWOULDBLOCK ||
        (n == -1 && *sceNetErrnoLoc() == SCE_NET_EWOULDBLOCK)) return 0;
    return n;
}
