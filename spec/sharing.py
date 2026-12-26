"""Shared desktop requirements for tetron-wm (WMSHARE-*): how the daemon serves
the terminals connected to one session."""
from libspec import Requirement


class SharedDesktop(Requirement):
    """REQUIREMENT-ID: WMSHARE-001

    One session shows on several terminals at once. The client that attached
    normally or with `attach -d` is the host; `tetron-wm attach -r` joins as a
    guest who sees the desktop. A guest needs a host: without one it is refused
    with a message. At most eight guests join. A guest terminal of another size
    shows a part of the desktop, follows the pointer and the text caret, and
    can be moved over it with the arrow keys, the wheel or by dragging. The
    menubar of the host shows a red marker while anybody watches; its menu, and
    leader u, remove one guest or all.
    """


class ControllerInput(Requirement):
    """REQUIREMENT-ID: WMSHARE-002

    Only the input of the client in control reaches the session, and only its
    terminal size sets the size of the desktop. The daemon drops everything
    else a viewer sends, by an allow list, because the client runs on the
    viewer's side of the connection. A viewer never receives the clipboard, a
    system switch, a full screen program or a dictation request, and its client
    ignores them: with a forced ssh command it runs as the host user.
    """


class PicturesForEveryTerminal(Requirement):
    """REQUIREMENT-ID: WMSHARE-003

    Every terminal shows the best pictures it can. The daemon sends the same
    pictures to all clients; a client whose terminal lacks Kitty graphics, or
    draws no layer below the text, draws them as colour blocks. Where the cells
    under a picture already show it (icons), those cells stay. A black and
    white terminal gets no blocks. A session with one client works as before.
    """


class HostLeaves(Requirement):
    """REQUIREMENT-ID: WMSHARE-006

    When the connection of the host drops, or the host leaves for a system
    switch or a full screen program, the guests keep the desktop for 60 seconds
    and see the time left; a client that attaches in that time is the host. A
    host that detaches ends the visit of all guests at once, with a message.
    After a reload the guests come back by themselves and wait for the host.
    """


class SlowClient(Requirement):
    """REQUIREMENT-ID: WMSHARE-005

    A client that reads slowly, or not at all, never holds up the render loop:
    input, apps and other clients go on. At most one message is under way to a
    client. What changes meanwhile is not queued; when the client has read its
    message it gets the difference between the screen it has and the newest
    one, so it skips frames and never ends with a wrong screen. Data that is
    sent once (picture bytes, the clipboard, a dictation request) waits until
    it can go out. The last message to a client that is told to leave (detach,
    switch, takeover, reload) arrives also when that client is behind.
    """
