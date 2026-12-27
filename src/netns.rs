//! A network namespace whose every route ends at a counting sink, for the
//! Linux page cage proof (design footplate-fpfs, section 3.5): what a page
//! sends to any address, by any protocol, is read here, counted by its
//! destination and protocol, and never written anywhere.
//!
//! `enter` makes the namespace in the calling process, which must still have
//! one thread: a user namespace that maps the person's own uid and gid to
//! themselves, a network namespace with loopback up, and a mount namespace
//! where `/etc/resolv.conf` names 127.0.0.1, where the proof counts every
//! lookup, where `/etc/nsswitch.conf` resolves a host by the hosts file and
//! that resolver alone (`hosts: files dns`), and where the sockets of the
//! system's resolving daemons (systemd-resolved, avahi, nscd) are hidden,
//! since they would resolve outside it: a network namespace does not cut a
//! unix socket on the file system, and nss-resolve, ahead of `dns` on a
//! systemd system, asks resolved over one. The process keeps the namespace's
//! capabilities, so it can open a packet socket and set the routes; the
//! programs WebKit starts lose them, and bubblewrap runs as the person.
//! `Sink::open` makes the namespace's own loopback device the default route
//! for IPv4 and IPv6 and counts what goes out over it, on a packet socket
//! read by a thread of its own: no device is made, so no kernel module is
//! needed for one (design footplate-qyd9, section 3.2). A packet the socket
//! lost is counted too (`Sink::finish`), and fails the proof.
//!
//! The proof calls this itself, in every Linux build: the script starts it,
//! and so does footplate on a build not proved. The rules
//! (what a packet is to, which are the kernel's own) are plain functions,
//! tested on any system; what calls the system is Linux's.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// Where a packet was bound: its destination, protocol and, for TCP and
/// UDP, its port.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Target {
    pub to: IpAddr,
    pub protocol: u8,
    pub port: u16,
}

impl std::fmt::Display for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let protocol = match self.protocol {
            1 => "icmp",
            6 => "tcp",
            17 => "udp",
            58 => "icmp6",
            n => return write!(f, "{} protocol {n}", self.to),
        };
        match self.protocol {
            6 | 17 => write!(f, "{} {protocol} {}", self.to, self.port),
            _ => write!(f, "{} {protocol}", self.to),
        }
    }
}

/// IPv6's extension headers that carry the next header in their first byte
/// and their length in 8-byte units, less one, in the second: hop-by-hop,
/// routing and destination options.
const EXTENSIONS: [u8; 3] = [0, 43, 60];

/// What an IP packet read off the packet socket is bound to; None where it is
/// too short to say.
pub fn packet_target(packet: &[u8]) -> Option<Target> {
    let (to, mut protocol, mut at) = match packet.first()? >> 4 {
        4 => {
            let header = usize::from(packet.first()? & 0x0f) * 4;
            let to: [u8; 4] = packet.get(16..20)?.try_into().ok()?;
            (IpAddr::V4(Ipv4Addr::from(to)), *packet.get(9)?, header)
        }
        6 => {
            let to: [u8; 16] = packet.get(24..40)?.try_into().ok()?;
            (IpAddr::V6(Ipv6Addr::from(to)), *packet.get(6)?, 40)
        }
        _ => return None,
    };
    if to.is_ipv6() {
        // Fragments (44) carry their next header too, in 8 bytes.
        while EXTENSIONS.contains(&protocol) || protocol == 44 {
            let next = *packet.get(at)?;
            at += match protocol {
                44 => 8,
                _ => (usize::from(*packet.get(at + 1)?) + 1) * 8,
            };
            protocol = next;
        }
    }
    let port = match protocol {
        6 | 17 => packet
            .get(at + 2..at + 4)
            .map(|p| u16::from_be_bytes([p[0], p[1]]))
            .unwrap_or(0),
        _ => 0,
    };
    Some(Target { to, protocol, port })
}

/// The kernel's own chatter on a link it brings up, which no page sends:
/// ICMPv6 to `ff02::/16` (router and neighbour solicitations, multicast
/// listener reports). A page's UDP to the same group is counted.
pub fn left_out(target: &Target) -> bool {
    match target.to {
        IpAddr::V6(to) => target.protocol == 58 && to.segments()[0] == 0xff02,
        IpAddr::V4(_) => false,
    }
}

/// The namespace's own addresses, which every packet over `lo` between the
/// proof's own programs is bound to: the listeners there count those.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn own(target: &Target) -> bool {
    match target.to {
        IpAddr::V4(to) => to.is_loopback() || to == SINK_V4,
        IpAddr::V6(to) => to.is_loopback() || to == SINK_V6,
    }
}

/// The control the sink must count before a page loads: a TCP attempt to
/// an address reserved for documentation, which no network routes.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub const CONTROL: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 1);

/// The sink's own addresses on `lo`: a source for what the namespace sends
/// off the machine. Nothing answers at either.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const SINK_V4: Ipv4Addr = Ipv4Addr::new(10, 233, 0, 1);
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const SINK_V6: Ipv6Addr = Ipv6Addr::new(0xfd00, 0x0233, 0, 0, 0, 0, 0, 1);

/// What the resolver file says inside the namespace.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub const RESOLV_CONF: &str = "nameserver 127.0.0.1\noptions attempts:1 timeout:1\n";

/// The line that resolves a host inside the namespace: the hosts file,
/// then the resolver of `RESOLV_CONF`. No `resolve`, `mdns` or
/// `myhostname`, each of which answers outside the namespace's resolver.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub const HOSTS_LINE: &str = "hosts: files dns";

/// The system's `nsswitch.conf` (`text`, empty where it has none) with its
/// `hosts:` line made `HOSTS_LINE`, or that line added where it has none;
/// every other database as the system has it, so that the person's name
/// and groups still resolve.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn nsswitch(text: &str) -> String {
    let mut out = String::new();
    let mut hosts = false;
    for line in text.lines() {
        match line.trim_start().starts_with("hosts:") {
            true if !hosts => {
                hosts = true;
                out.push_str(HOSTS_LINE);
            }
            true => continue,
            false => out.push_str(line),
        }
        out.push('\n');
    }
    if !hosts {
        out.push_str(HOSTS_LINE);
        out.push('\n');
    }
    out
}

/// The folders a system's resolving daemons answer on: a name asked of them
/// would be resolved outside the namespace, so each is hidden under an
/// empty one, and the system's resolver falls back to the file.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub const HIDDEN: &[&str] = &["/run/systemd/resolve", "/run/avahi-daemon", "/run/nscd"];

#[cfg(target_os = "linux")]
pub use system::{Sink, enter};

#[cfg(target_os = "linux")]
mod system {
    use super::*;
    use std::collections::BTreeMap;
    use std::ffi::CString;
    use std::os::fd::{AsRawFd as _, FromRawFd as _, OwnedFd};
    use std::path::Path;
    use std::sync::{Arc, Mutex, MutexGuard};

    fn failed(what: &str) -> String {
        format!("{what}: {}", std::io::Error::last_os_error())
    }

    /// Enters a user, network and mount namespace of the process's own, with
    /// loopback up, the resolver file of `folder` bound over
    /// `/etc/resolv.conf`, an `nsswitch.conf` that asks it alone for a host
    /// bound over the system's, and the resolving daemons' folders hidden. The
    /// process must have one thread: the kernel refuses a user namespace to
    /// any other.
    pub fn enter(folder: &Path) -> Result<(), String> {
        // SAFETY: plain calls; the ids are the process's own.
        let (uid, gid) = unsafe { (libc::getuid(), libc::getgid()) };
        // SAFETY: as above; refused where the process has threads.
        if unsafe { libc::unshare(libc::CLONE_NEWUSER | libc::CLONE_NEWNET | libc::CLONE_NEWNS) }
            != 0
        {
            return Err(failed(
                "the namespace could not be made (does this system allow a user namespace?)",
            ));
        }
        let write = |path: &str, text: String| {
            std::fs::write(path, text).map_err(|e| format!("{path}: {e}"))
        };
        write("/proc/self/setgroups", "deny".into())?;
        write("/proc/self/uid_map", format!("{uid} {uid} 1"))?;
        write("/proc/self/gid_map", format!("{gid} {gid} 1"))?;
        // SAFETY: C strings, and flags that change only this namespace's
        // mounts.
        unsafe {
            if libc::mount(
                std::ptr::null(),
                c"/".as_ptr(),
                std::ptr::null(),
                libc::MS_REC | libc::MS_PRIVATE,
                std::ptr::null(),
            ) != 0
            {
                return Err(failed("the mounts could not be made private"));
            }
        }
        let resolv = folder.join("resolv.conf");
        std::fs::write(&resolv, RESOLV_CONF).map_err(|e| format!("{}: {e}", resolv.display()))?;
        bind(&resolv, Path::new("/etc/resolv.conf"))?;
        let system = Path::new("/etc/nsswitch.conf");
        let switch = folder.join("nsswitch.conf");
        let text = std::fs::read_to_string(system).unwrap_or_default();
        std::fs::write(&switch, nsswitch(&text))
            .map_err(|e| format!("{}: {e}", switch.display()))?;
        // A system with none resolves as glibc does by default, `files dns`
        // for a host, and has no file to bind over.
        if system.exists() {
            bind(&switch, system)?;
        }
        let empty = folder.join("hidden");
        std::fs::create_dir_all(&empty).map_err(|e| format!("{}: {e}", empty.display()))?;
        for hidden in HIDDEN {
            if Path::new(hidden).is_dir() {
                bind(&empty, Path::new(hidden))?;
            }
        }
        up(c"lo")
    }

    fn bind(from: &Path, over: &Path) -> Result<(), String> {
        let (Ok(from_c), Ok(over_c)) = (
            CString::new(from.as_os_str().as_encoded_bytes()),
            CString::new(over.as_os_str().as_encoded_bytes()),
        ) else {
            return Err(format!("{} has a nul in its path", from.display()));
        };
        // SAFETY: C strings; a bind of this namespace's alone.
        let bound = unsafe {
            libc::mount(
                from_c.as_ptr(),
                over_c.as_ptr(),
                std::ptr::null(),
                libc::MS_BIND,
                std::ptr::null(),
            )
        };
        match bound {
            0 => Ok(()),
            _ => Err(failed(&format!(
                "{} could not be bound over {}",
                from.display(),
                over.display()
            ))),
        }
    }

    fn socket(family: libc::c_int) -> Result<OwnedFd, String> {
        // SAFETY: a plain socket, owned at once.
        let fd = unsafe { libc::socket(family, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
        match fd {
            -1 => Err(failed("a socket for the interfaces")),
            // SAFETY: the descriptor just made.
            fd => Ok(unsafe { OwnedFd::from_raw_fd(fd) }),
        }
    }

    fn ifreq(name: &std::ffi::CStr) -> libc::ifreq {
        // SAFETY: a plain C struct, zero where it is not set.
        let mut request: libc::ifreq = unsafe { std::mem::zeroed() };
        for (to, from) in request.ifr_name.iter_mut().zip(name.to_bytes()) {
            *to = *from as libc::c_char;
        }
        request
    }

    /// Brings the interface `name` up.
    fn up(name: &std::ffi::CStr) -> Result<(), String> {
        let fd = socket(libc::AF_INET)?;
        let mut request = ifreq(name);
        // SAFETY: the request names the interface; the kernel fills and
        // reads its flags.
        unsafe {
            if libc::ioctl(fd.as_raw_fd(), libc::SIOCGIFFLAGS, &mut request) != 0 {
                return Err(failed(&format!("{name:?}'s flags")));
            }
            request.ifr_ifru.ifru_flags |= (libc::IFF_UP | libc::IFF_RUNNING) as libc::c_short;
            if libc::ioctl(fd.as_raw_fd(), libc::SIOCSIFFLAGS, &request) != 0 {
                return Err(failed(&format!("{name:?} could not be brought up")));
            }
        }
        Ok(())
    }

    // linux/ipv6_route.h and linux/ipv6.h, which libc does not copy.
    #[repr(C)]
    struct In6Rtmsg {
        dst: libc::in6_addr,
        src: libc::in6_addr,
        gateway: libc::in6_addr,
        kind: u32,
        dst_len: u16,
        src_len: u16,
        metric: u32,
        info: libc::c_ulong,
        flags: u32,
        ifindex: libc::c_int,
    }

    #[repr(C)]
    struct In6Ifreq {
        addr: libc::in6_addr,
        prefixlen: u32,
        ifindex: libc::c_int,
    }

    fn v4(address: Ipv4Addr) -> libc::sockaddr {
        let address = libc::sockaddr_in {
            sin_family: libc::AF_INET as libc::sa_family_t,
            sin_port: 0,
            sin_addr: libc::in_addr {
                s_addr: u32::from(address).to_be(),
            },
            sin_zero: [0; 8],
        };
        // SAFETY: a sockaddr_in fits a sockaddr, as the kernel reads it.
        unsafe { std::mem::transmute::<libc::sockaddr_in, libc::sockaddr>(address) }
    }

    /// The buffer the packet socket asks for, of which the kernel gives what
    /// it allows; and the one the `drop` break asks for, too small on
    /// purpose.
    const BUFFER: libc::c_int = 8 * 1024 * 1024;
    const BUFFER_SMALL: libc::c_int = 4096;

    /// What the packet socket heard so far: the packets by target, and why
    /// it could not be read, where it could not.
    #[derive(Default)]
    struct Heard {
        packets: BTreeMap<Target, usize>,
        trouble: Option<String>,
    }

    /// Loopback as the namespace's default route, and what went out over it,
    /// counted.
    pub struct Sink {
        socket: Arc<OwnedFd>,
        heard: Arc<Mutex<Heard>>,
    }

    impl Sink {
        /// Opens a packet socket on `lo`, gives `lo` an address of each
        /// family, and, where `route`, makes it the default route of both.
        /// Without `route` the sink hears nothing, which its control must
        /// find. Where `lossy`, its buffer is too small and a burst is sent
        /// before anything reads it, so that packets are lost, which
        /// `finish` must say.
        pub fn open(route: bool, lossy: bool) -> Result<Sink, String> {
            let name = c"lo";
            let inet = socket(libc::AF_INET)?;
            let mut request = ifreq(name);
            // SAFETY: the kernel fills the index of the device named.
            if unsafe { libc::ioctl(inet.as_raw_fd(), libc::SIOCGIFINDEX, &mut request) } != 0 {
                return Err(failed("the index of lo"));
            }
            // SAFETY: the union's index, which the call set.
            let index = unsafe { request.ifr_ifru.ifru_ifindex };
            // Before any route: nothing goes out that it does not hear.
            let heard_by = packet_socket(index, if lossy { BUFFER_SMALL } else { BUFFER })?;
            // An alias, so that lo keeps 127.0.0.1, where the listeners are.
            let mut request = ifreq(c"lo:1");
            request.ifr_ifru.ifru_addr = v4(SINK_V4);
            // SAFETY: the request names the device and carries its address.
            if unsafe { libc::ioctl(inet.as_raw_fd(), libc::SIOCSIFADDR, &request) } != 0 {
                return Err(failed("the sink's IPv4 address"));
            }
            let inet6 = socket(libc::AF_INET6)?;
            let address = In6Ifreq {
                addr: libc::in6_addr {
                    s6_addr: SINK_V6.octets(),
                },
                prefixlen: 128,
                ifindex: index,
            };
            // SAFETY: the address of the device by its index.
            if unsafe { libc::ioctl(inet6.as_raw_fd(), libc::SIOCSIFADDR, &address) } != 0 {
                return Err(failed("the sink's IPv6 address"));
            }
            if route {
                // SAFETY: a plain C struct, zero where it is not set.
                let mut entry: libc::rtentry = unsafe { std::mem::zeroed() };
                entry.rt_dst = v4(Ipv4Addr::UNSPECIFIED);
                entry.rt_genmask = v4(Ipv4Addr::UNSPECIFIED);
                entry.rt_flags = libc::RTF_UP;
                entry.rt_dev = name.as_ptr() as *mut libc::c_char;
                // SAFETY: a route over the device, whose name outlives the
                // call.
                if unsafe { libc::ioctl(inet.as_raw_fd(), libc::SIOCADDRT, &entry) } != 0 {
                    return Err(failed("the IPv4 default route"));
                }
                let entry = In6Rtmsg {
                    dst: libc::in6_addr { s6_addr: [0; 16] },
                    src: libc::in6_addr { s6_addr: [0; 16] },
                    gateway: libc::in6_addr { s6_addr: [0; 16] },
                    kind: 0,
                    dst_len: 0,
                    src_len: 0,
                    metric: 1,
                    info: 0,
                    // Without RTF_LOCAL the kernel makes an IPv6 route over
                    // lo one that rejects: the packet is counted nowhere,
                    // and its sender is told of no error.
                    flags: u32::from(libc::RTF_UP) | libc::RTF_LOCAL,
                    ifindex: index,
                };
                // SAFETY: a route over the device by its index.
                if unsafe { libc::ioctl(inet6.as_raw_fd(), libc::SIOCADDRT, &entry) } != 0 {
                    return Err(failed("the IPv6 default route"));
                }
            }
            if lossy {
                burst().map_err(|err| format!("the burst to lose: {err}"))?;
            }
            let sink = Sink {
                socket: Arc::new(heard_by),
                heard: Arc::default(),
            };
            let (socket, heard) = (sink.socket.clone(), sink.heard.clone());
            std::thread::Builder::new()
                .name("footplate sink".into())
                .spawn(move || {
                    let mut ready = libc::pollfd {
                        fd: socket.as_raw_fd(),
                        events: libc::POLLIN,
                        revents: 0,
                    };
                    // Waited for outside the lock, read under it: whoever
                    // holds the lock finds no packet read and not counted.
                    loop {
                        // SAFETY: one descriptor, which this thread holds.
                        unsafe { libc::poll(&mut ready, 1, -1) };
                        let mut heard = held(&heard);
                        drain(&socket, &mut heard);
                        if heard.trouble.is_some() {
                            return;
                        }
                    }
                })
                .map_err(|e| format!("the sink's thread: {e}"))?;
            Ok(sink)
        }

        /// What the sink counted so far, by target.
        pub fn counted(&self) -> BTreeMap<Target, usize> {
            held(&self.heard).packets.clone()
        }

        /// Forgets what was counted: the controls' packets are not the
        /// page's. What was lost by then is not forgotten: the kernel keeps
        /// that count until `finish` reads it.
        pub fn clear(&self) {
            let mut heard = held(&self.heard);
            drain(&self.socket, &mut heard);
            heard.packets.clear();
        }

        /// Ends the run: reads what is left, and answers what was counted
        /// since `clear`, by target, and how many packets the socket lost
        /// since it was opened. An error where either could not be read,
        /// since the count is then not known to be whole.
        pub fn finish(self) -> Result<(BTreeMap<Target, usize>, usize), String> {
            let mut heard = held(&self.heard);
            drain(&self.socket, &mut heard);
            if let Some(trouble) = heard.trouble.take() {
                return Err(trouble);
            }
            // The kernel's count starts from zero at each read, and this is
            // the only one.
            Ok((std::mem::take(&mut heard.packets), lost(&self.socket)?))
        }
    }

    fn held(heard: &Mutex<Heard>) -> MutexGuard<'_, Heard> {
        heard.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A packet socket that hears the device of `index` alone, each packet
    /// from its IP header on, with a buffer of `buffer` bytes asked for.
    fn packet_socket(index: libc::c_int, buffer: libc::c_int) -> Result<OwnedFd, String> {
        let every = (libc::ETH_P_ALL as u16).to_be();
        // SAFETY: a plain socket, owned at once.
        let fd = unsafe {
            libc::socket(
                libc::AF_PACKET,
                libc::SOCK_DGRAM | libc::SOCK_CLOEXEC,
                every.into(),
            )
        };
        if fd == -1 {
            return Err(failed("a packet socket"));
        }
        // SAFETY: the descriptor just made.
        let fd = unsafe { OwnedFd::from_raw_fd(fd) };
        // SAFETY: an int's address and its size.
        let asked = unsafe {
            libc::setsockopt(
                fd.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_RCVBUF,
                (&raw const buffer).cast(),
                size_of::<libc::c_int>() as libc::socklen_t,
            )
        };
        if asked != 0 {
            return Err(failed("the packet socket's buffer"));
        }
        // SAFETY: a plain C struct, zero where it is not set.
        let mut at: libc::sockaddr_ll = unsafe { std::mem::zeroed() };
        at.sll_family = libc::AF_PACKET as libc::sa_family_t;
        at.sll_protocol = every;
        at.sll_ifindex = index;
        // SAFETY: the address and its size.
        let bound = unsafe {
            libc::bind(
                fd.as_raw_fd(),
                (&raw const at).cast(),
                size_of::<libc::sockaddr_ll>() as libc::socklen_t,
            )
        };
        match bound {
            0 => Ok(fd),
            _ => Err(failed("the packet socket on lo")),
        }
    }

    /// Reads every packet waiting at the socket and counts it, and never
    /// writes one: nothing leaves the namespace.
    fn drain(socket: &OwnedFd, heard: &mut Heard) {
        let mut packet = [0u8; 65536];
        loop {
            // SAFETY: a plain C struct, zero where it is not set.
            let mut from: libc::sockaddr_ll = unsafe { std::mem::zeroed() };
            let mut len = size_of::<libc::sockaddr_ll>() as libc::socklen_t;
            // SAFETY: the kernel fills the buffer and the address, each
            // within the size given.
            let n = unsafe {
                libc::recvfrom(
                    socket.as_raw_fd(),
                    packet.as_mut_ptr().cast(),
                    packet.len(),
                    libc::MSG_DONTWAIT,
                    (&raw mut from).cast(),
                    &mut len,
                )
            };
            let Ok(n) = usize::try_from(n) else {
                let err = std::io::Error::last_os_error();
                match err.kind() {
                    std::io::ErrorKind::Interrupted => continue,
                    std::io::ErrorKind::WouldBlock => {}
                    _ => {
                        heard.trouble = Some(format!("the packet socket could not be read: {err}"))
                    }
                }
                return;
            };
            // Each packet is heard going out and again coming in.
            if from.sll_pkttype != libc::PACKET_OUTGOING {
                continue;
            }
            let Some(target) = packet_target(&packet[..n]) else {
                continue;
            };
            if left_out(&target) || own(&target) {
                continue;
            }
            *heard.packets.entry(target).or_default() += 1;
        }
    }

    /// How many packets the kernel dropped for want of room in the socket's
    /// buffer since this was last read.
    fn lost(socket: &OwnedFd) -> Result<usize, String> {
        // SAFETY: a plain C struct of two counts.
        let mut stats: libc::tpacket_stats = unsafe { std::mem::zeroed() };
        let mut len = size_of::<libc::tpacket_stats>() as libc::socklen_t;
        // SAFETY: the kernel fills the struct, within the size given.
        let read = unsafe {
            libc::getsockopt(
                socket.as_raw_fd(),
                libc::SOL_PACKET,
                libc::PACKET_STATISTICS,
                (&raw mut stats).cast(),
                &mut len,
            )
        };
        match read {
            0 => Ok(stats.tp_drops as usize),
            _ => Err(failed("the count of lost packets could not be read")),
        }
    }

    /// More datagrams off the machine than the small buffer holds.
    fn burst() -> std::io::Result<()> {
        let from = std::net::UdpSocket::bind("0.0.0.0:0")?;
        for _ in 0..200 {
            from.send_to(b"lost", "203.0.113.7:9")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v4_packet(to: [u8; 4], protocol: u8, port: u16) -> Vec<u8> {
        let mut p = vec![0x45, 0, 0, 40, 0, 0, 0x40, 0, 64, protocol, 0, 0];
        p.extend([10, 233, 0, 1]);
        p.extend(to);
        p.extend([0xc3, 0x50]);
        p.extend(port.to_be_bytes());
        p.extend([0; 16]);
        p
    }

    fn v6_packet(to: Ipv6Addr, next: u8, extension: Option<u8>, port: u16) -> Vec<u8> {
        let mut p = vec![0x60, 0, 0, 0, 0, 20, extension.map_or(next, |_| 0), 64];
        p.extend([0; 16]);
        p.extend(to.octets());
        if extension.is_some() {
            // A hop-by-hop header of 8 bytes: next, length 0, then padding.
            p.extend([next, 0, 0, 0, 0, 0, 0, 0]);
        }
        p.extend([0xc3, 0x50]);
        p.extend(port.to_be_bytes());
        p.extend([0; 16]);
        p
    }

    #[test]
    fn a_packet_is_counted_by_where_it_was_bound() {
        let tcp = packet_target(&v4_packet([203, 0, 113, 7], 6, 443)).unwrap();
        assert_eq!(tcp.to, IpAddr::V4(Ipv4Addr::new(203, 0, 113, 7)));
        assert_eq!((tcp.protocol, tcp.port), (6, 443));
        assert_eq!(tcp.to_string(), "203.0.113.7 tcp 443");
        let udp = packet_target(&v4_packet([198, 51, 100, 9], 17, 3478)).unwrap();
        assert_eq!(udp.to_string(), "198.51.100.9 udp 3478");
        let icmp = packet_target(&v4_packet([192, 0, 2, 1], 1, 0)).unwrap();
        assert_eq!(icmp.to_string(), "192.0.2.1 icmp");

        let doc: Ipv6Addr = "2001:db8::7".parse().unwrap();
        let six = packet_target(&v6_packet(doc, 6, None, 80)).unwrap();
        assert_eq!(six.to_string(), "2001:db8::7 tcp 80");
        // An extension header before TCP is stepped over.
        let hop = packet_target(&v6_packet(doc, 6, Some(0), 80)).unwrap();
        assert_eq!(hop, six);

        assert_eq!(packet_target(&[]), None);
        assert_eq!(packet_target(&[0x45, 0, 0]), None);
        assert_eq!(packet_target(&[0x10; 40]), None);
    }

    #[test]
    fn a_host_is_resolved_by_the_hosts_file_and_the_namespace_s_resolver_alone() {
        // The case the probe on footplate-0w6v read on Arch.
        let arch = "passwd: files systemd\ngroup: files [SUCCESS=merge] systemd\nhosts: mymachines resolve [!UNAVAIL=return] files myhostname dns\nnetworks: files\n";
        assert_eq!(
            nsswitch(arch),
            "passwd: files systemd\ngroup: files [SUCCESS=merge] systemd\nhosts: files dns\nnetworks: files\n"
        );
        // Debian's, with mdns ahead of dns, and a second hosts line.
        assert_eq!(
            nsswitch("hosts:          files mdns4_minimal [NOTFOUND=return] dns\n  hosts: dns\n"),
            "hosts: files dns\n"
        );
        // None, or no hosts line: the line is added.
        assert_eq!(nsswitch(""), "hosts: files dns\n");
        assert_eq!(
            nsswitch("passwd: files\n"),
            "passwd: files\nhosts: files dns\n"
        );
    }

    #[test]
    fn the_namespace_s_own_addresses_are_left_to_its_listeners() {
        let to = |to: &str| Target {
            to: to.parse().unwrap(),
            protocol: 6,
            port: 443,
        };
        for address in [
            "127.0.0.1",
            "127.0.0.53",
            "10.233.0.1",
            "::1",
            "fd00:233::1",
        ] {
            assert!(own(&to(address)), "{address}");
        }
        for address in [
            "203.0.113.7",
            "10.233.0.2",
            "10.0.0.5",
            "0.0.0.0",
            "224.0.0.251",
            "2001:db8::1",
            "fd00:233::2",
            "fe80::1",
            "::",
            "::ffff:127.0.0.1",
        ] {
            assert!(!own(&to(address)), "{address}");
        }
    }

    #[test]
    fn only_the_kernel_s_own_link_chatter_is_left_out() {
        let solicit: Ipv6Addr = "ff02::2".parse().unwrap();
        let rs = packet_target(&v6_packet(solicit, 58, None, 0)).unwrap();
        assert!(left_out(&rs));
        let mdns: Ipv6Addr = "ff02::fb".parse().unwrap();
        assert!(!left_out(
            &packet_target(&v6_packet(mdns, 17, None, 5353)).unwrap()
        ));
        let site: Ipv6Addr = "ff05::2".parse().unwrap();
        assert!(!left_out(
            &packet_target(&v6_packet(site, 58, None, 0)).unwrap()
        ));
        assert!(!left_out(
            &packet_target(&v4_packet([224, 0, 0, 251], 17, 5353)).unwrap()
        ));
    }
}
