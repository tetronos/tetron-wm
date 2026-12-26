"""Desktop notification requirements for tetron-wm (WMNOTE-*): where messages
come from, how they show, what a click does, and how untrusted text is handled."""
from libspec import Requirement


class NotificationSources(Requirement):
    """REQUIREMENT-ID: WMNOTE-001

    A message comes from a hosted app's output (OSC 9, OSC 777 `notify`,
    OSC 99), from another program over D-Bus (`org.freedesktop.Notifications`),
    from `tetron-wm notify`, or from the MCP tool `notify`. All of them take
    one path to the screen. A message in the output of the focused window is
    not shown, as terminals do; the other sources always show. OSC 9 with a
    number as its first field is ConEmu's progress report and not a message. A
    terminal bell adds a row to the tray list and no card.
    """


class NotificationCards(Requirement):
    """REQUIREMENT-ID: WMNOTE-002

    With `notify_popups` a message shows as a card at the top right for
    `notify_secs` seconds, or the time its sender asks for; a critical one
    without a time of its own, and a time of 0, stay until clicked. At most
    three cards show, newest on top, and one that waits does not age. A card
    takes no keyboard input, and a press on it never reaches the window below.
    Each message is also a row in the tray list until it is opened or
    dismissed (a transient D-Bus one goes with its card). A message its sender
    withdraws loses the card and keeps the row. The list opens from the
    menubar, from the Info menu and with leader b, also when it is empty.
    """


class NotificationClick(Requirement):
    """REQUIREMENT-ID: WMNOTE-003

    A click on a card or its row focuses the app window the sender runs in,
    found by the sender's process and its parents, and a D-Bus sender that
    gave a `default` action gets `ActionInvoked`. The `x` only dismisses. A
    D-Bus sender gets `NotificationClosed` with the reason when its message
    leaves the list. The `actions` capability is announced, because browsers
    give a `default` action only where it is; other action buttons are not
    drawn.
    """


class NotificationBusName(Requirement):
    """REQUIREMENT-ID: WMNOTE-004

    tetron-wm never takes the D-Bus name from a program that owns it; it waits
    in the bus's queue. With `notify_dbus = "auto"` it does not ask for the
    name when `DISPLAY` or `WAYLAND_DISPLAY` is set, because that graphical
    desktop shows notifications itself. No bus is not an error for the user:
    the log says so once.
    """


class NotificationTextIsUntrusted(Requirement):
    """REQUIREMENT-ID: WMNOTE-005

    Title and body lose control and text direction characters and are bounded
    in length; pending messages are bounded per app, on the bus queue and in
    the tray list. The text is not written to the log, only the sender's name.
    """
