#!/usr/bin/env python3
"""Run a command on a 200x55 pty that reports 8x16 pixel cells, and drain its output.
tmux reports no pixel size, so tetron-wm would draw no graphics under it."""
import fcntl, os, pty, struct, sys, termios

pid, fd = pty.fork()
if pid == 0:
    fcntl.ioctl(0, termios.TIOCSWINSZ, struct.pack("HHHH", 55, 200, 1600, 880))
    os.execvp(sys.argv[1], sys.argv[1:])
try:
    while os.read(fd, 65536):
        pass
except OSError:
    pass
os.waitpid(pid, 0)
