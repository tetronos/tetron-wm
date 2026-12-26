"""Shared desktop requirements for tetron-wm (WMSHARE-*): how the daemon serves
the terminals connected to one session."""
from libspec import Requirement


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
