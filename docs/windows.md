# footplate on Windows

Where footplate runs on Windows, and where its yard is. Part of footplate's
manual; the [README](../README.md) is the front door.

## Windows

footplate runs on Windows (x86_64) against a yard at an address, and against
no other: a yard of this machine is reached by a unix socket, which Windows
has not, so the yard is on another machine, or in WSL2. The window offers
no yard **On This Machine**, sets none up, fetches no yardr, and has no
Start or Stop. The entry `this machine`, which the settings always list,
cannot be opened: opening it says so and offers **Add Yard…**, which is in the
menu too, and on `Ctrl+N`. Its ways are the other two, **At an Address** and
**Hosted**, which [A yard at an address](yards.md#a-yard-at-an-address) and
[A hosted yard](yards.md#a-hosted-yard) describe. The calls, the stream and the
pairing are the same over TCP, with TLS trusted by the roots Windows
trusts.

**Where it keeps things.** The settings are
`%APPDATA%\footplate\settings.json`, and the token of each paired yard is a
file beside them, `yard-<name>.token`, or the whole path a yard's
`token_file` names. footplate sets no mode on them and reads none: a user's
profile folder is private to that user by default (other users cannot read
it; administrators can), which is what mode 0600 stands for on a Mac or on
Linux, where a token file others can read is refused. Keep a token file in
the profile, and not in a folder others share. The line a failed call leaves
([A hosted yard](yards.md#a-hosted-yard)) is kept in `%LOCALAPPDATA%\footplate\footplate.log`,
this machine's own and not the roaming profile the settings are in.

**A yard on another machine.** As [A yard at an address](yards.md#a-yard-at-an-address)
has it: **Add Yard…**, **At an Address**, the `https://` address and the code
its operator opens with `yardr user device pair <user> <device> --url
https://...`.

**A yard in WSL2 on the same PC.** yardr runs inside WSL2, and footplate,
as a Windows program, reaches its listener at `http://localhost:<hook
port>`: plain http is accepted for `localhost`, and WSL2 forwards the
localhost ports of its virtual machine to Windows (`localhostForwarding` in
`.wslconfig`, on by default). footplate tries `localhost` at `127.0.0.1`
before `::1`, as Windows lists `::1` first and is slow to refuse a
connection there. The listener is the yard's setting `hook_addr`, port 8790
unless that says otherwise. In WSL2:

    yardr user device pair <user> <device> --url http://localhost:8790

then, in footplate, **Add Yard…**, **At an Address**, with that address and
the code it printed.

**A kept page.** Pages draws a kept page inside footplate on
Microsoft Edge WebView2 Runtime `158.0.4370.61`, held to the same cage as on
a Mac. That is the only version listed in `PROVED_WEBVIEW2` in `src/webview.rs`.
With any other version or no runtime, the pane says why it cannot draw the
page. The yard's operator can use **Open in Browser** to see it there.
footplate installs no runtime. The proof runs in Git Bash with
`scripts/test-page-cage.sh`. [Building](building.md#the-page-cages-proof)
says how it runs and where its line goes. A web view keeps WebView2's data
in a folder of its run's own, `%LOCALAPPDATA%\footplate\WebView2\process-<pid>`
(the temporary folder's `footplate-WebView2` where there is no
`%LOCALAPPDATA%`). footplate removes it once WebView2's browser process has
let go of it, when the last view is gone. On closing the window footplate
waits up to 1.75 seconds for that notification; when the wait runs out, it
says in the log that the browser process had not exited and that the folder
is left for the next run. At a run's first view it also removes the
`process-*` folders of runs that no longer run. A folder it cannot remove
(still in use, or its number taken by another program) stays, with a line
in the log.

Belt 2 of the cage turns off web messages and host objects. WebView2 can
still let a page call `postMessage` and return a proxy for a host object.
The proof tries to resolve `chrome.webview.hostObjects.footplate`. In a
debug build, `add_WebMessageReceived` registers a handler that only counts
messages for that view. The proof reads the count with `WebView::web_messages()`.
It fails if the object resolves or any message reaches the host.

When you or a script follow a link in a kept page, footplate cancels the
navigation and offers to open the link outside the view if the cage allows
it. WebView2 158 can leave a blank error page. When WebView2 reports that
the cancelled navigation failed, footplate reloads the kept page once from
memory. You lose your scroll position and the page's scripts start over.
A script could follow a link on every load, so each view allows two
restore attempts for navigations WebView2 attributes to scripts and eight
for those it attributes to you. If the page stays blank after either
limit, reopen it to see it again.

**The menus.** They open from the button at the rail's top, or with `F10`
([The menus and the keys](window.md#the-menus-and-the-keys)).

**Left out of Windows for now.** The system's unlock before a weighty
approval: the card asks for the ask's number typed back, as it does where a
system offers none, and a save of a stage file or a prompt and a copy of a
repository's flows ask for a name typed back: the stage's, the group's or crew
member's, or the depot's. System notifications, which the settings say there are
none of; the item in the tray, whose setting is not shown; the number on
the taskbar. The title bar is the system's. An installer, and signing, are
for later. The release's zip is not signed, and [Installing](../README.md#windows-pc) says
what Windows shows for that. A release build is a console-less
`footplate.exe`, but for `--version`, which attaches to the console of the
prompt that ran it and prints its line there. A prompt does not wait for a
program with no console, so the line can come after the next prompt.
