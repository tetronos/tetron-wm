"""Shared desktop requirements for tetron-wm (WMSHARE-*): how the daemon serves
the terminals connected to one session."""
from libspec import Requirement


class SharedDesktop(Requirement):
    """REQUIREMENT-ID: WMSHARE-001

    One session shows on several terminals at once. The client in control is the
    host: the last one that attached normally or with `attach -d` or `-c`, or that took
    control back (WMSHARE-004). `tetron-wm attach -r` joins as a guest who sees
    the desktop. A guest needs a host: without one it is refused
    with a message. At most eight guests join. A guest terminal of another size
    shows a part of the desktop, follows the pointer and the text caret, and
    can be moved over it with the arrow keys, the wheel or by dragging. The
    menubar of the host shows a red marker while anybody watches; its menu, and
    leader u, remove one viewer or all.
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


class ControlMoves(Requirement):
    """REQUIREMENT-ID: WMSHARE-004

    `tetron-wm attach -d` (`--detach`) takes the session over: every
    other client is detached, guests too, with a message that says who took
    over. One that may have control also learns how to come back.

    `tetron-wm attach -c` (`--control`) takes control, and the client that had
    it stays connected and watches, like the guests, sees who has control, and takes it back with
    the key t or a click. The daemon accepts that only from a client that had
    control; a guest (`attach -r`) never gets it. When the host detaches,
    control returns to the client that had it last. What the old host had begun
    (a drag, a pressed mouse button in an app, an open menu, dictation) ends
    first. Keys typed on after losing control do nothing until two seconds pass
    without one. An older client that can not watch is detached with a message.
    """


class WindowsFitTheNewTerminal(Requirement):
    """REQUIREMENT-ID: WMSHARE-007

    When control moves, the desktop gets the size of the new terminal.
    Maximized, snapped and tiled windows are laid out again for it. A floating
    window that no longer fits is made smaller or moved inside; it returns to
    its old place when the size it was made for is back, unless the user moved
    or resized it meanwhile. Apps get the new size of their windows.
    """


class HostLeaves(Requirement):
    """REQUIREMENT-ID: WMSHARE-006

    When the connection of the host drops, or the host leaves for a system
    switch or a full screen program, the guests keep the desktop for 60 seconds
    and see the time left; a client that attaches in that time is the host. A
    client that had control before can take it at once, and gets it when the
    time is over. Without one, a host that detaches ends the visit of all guests
    at once, with a message. After a reload the viewers come back by themselves
    and wait for the host; if it stays away, one that had control is the host.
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
