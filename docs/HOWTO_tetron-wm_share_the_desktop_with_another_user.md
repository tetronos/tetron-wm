# How to share the tetron-wm desktop with another user

Several terminals can show the same running desktop at once. One of them has control: its keyboard and mouse work, and its size is the size of the desktop. All others watch. This works between terminals on one computer and over ssh, needs no extra program, and opens no port.

Use it to help somebody, to work on a problem together, or to continue on the laptop what you started at the desk. To put the desktop on a TV see [HOWTO_tetron-wm_cast_the_desktop_to_a_chromecast.md](HOWTO_tetron-wm_cast_the_desktop_to_a_chromecast.md), and for a video call see `tetron-wm share` there.

## Quick start

1. The host starts `tetron-wm` as always.
2. The other person runs this on their own computer, where `host` is the computer with the desktop and `user` the account that runs it:

```
ssh -t user@host tetron-wm attach -r --as Anna
```

3. The host sees a red `ANNA WATCHING` in the menubar.

`-t` is needed because ssh gives a command no terminal by default. After a plain `ssh user@host`, type `tetron-wm attach -r` in the shell.

## Watch or control

| Command | What it does |
| --- | --- |
| `tetron-wm` or `tetron-wm attach` | control the desktop; refused while another terminal has control |
| `tetron-wm attach -c` (`--control`) | take control; the terminal that had it stays connected and watches |
| `tetron-wm attach -d` (`--detach`) | take the session over; terminals that have or had control are detached |
| `tetron-wm attach -r` (`--view`) | watch only; this terminal can never get control |

Use `-c` to work together, and `-d` when you move to another computer yourself, so that the old screen does not keep showing your work. Guests who watch with `-r` stay in both cases.

`--as NAME` sets the name the others see, and `-s SESSION` picks a named session. `tetron-wm ls` shows in the column GUESTS how many terminals watch.

There is no question to the host before somebody takes control. Anyone who can log in to the account can run `attach -c` or `-d`, so the ssh key is the permission. To let somebody only watch, give them a limited key (below).

## While you watch

The last row is a bar that says who has control and has buttons to click.

| Key or mouse | Action |
| --- | --- |
| arrow keys, `PageUp`, `PageDown`, `Home`, `End` | move the view, when the desktop is larger than your terminal |
| wheel (with `Shift` sideways), or drag | the same with the mouse |
| `f` | follow the pointer and the typing again |
| `t` | take control back (only on a terminal that had control before) |
| `q` | leave |

Every terminal shows the best pictures it can: real ones with Kitty graphics, else colored blocks.

## Move control

1. Somebody runs `tetron-wm attach -c`. The windows are laid out for that terminal. A floating window that does not fit is made smaller or moved inside, and returns to its place later.
2. The terminal that had control shows `NAME HAS CONTROL`. `t` takes control back.
3. When the terminal in control detaches (leader `q`), control returns to the one that had it last. If there is none, the visit of everyone else ends.

After you lose control, your keys do nothing until you pause for two seconds. This way the rest of a word you were typing does not press `t` or `q`.

Somebody who watches with `attach -r` and has a normal key presses `q` and runs `tetron-wm attach -c`.

A terminal that was detached by `attach -d` prints who took over. `tetron-wm attach -c` there takes control back and lets the other one watch.

## See and remove who watches

The red `WATCHING` marker stays in the menubar while anybody watches. Click it, or press leader `u`, for a menu that removes one viewer or all of them. A terminal that had control before is in this list too: a desktop left open elsewhere keeps showing what you do until you remove it or close it there.

At most 8 guests can watch at a time.

## When a connection drops

If the terminal in control loses its connection, the others keep the desktop for 60 seconds. Attach again in that time and everything goes on. A terminal that had control before can press `t` at once, and gets control when the time is over. Apps keep running in any case.

After a reload or an update the terminals that watch come back by themselves.

The server may notice a dead connection only after minutes, and until then the old terminal counts as in control. `tetron-wm attach -d` takes over at once. `ClientAliveInterval 15` in `/etc/ssh/sshd_config` makes the server notice sooner ([sshd_config manual](https://man.openbsd.org/sshd_config#ClientAliveInterval)).

## A key that can only watch

A normal ssh key gives a full shell. For somebody who should only watch, add their public key to `~/.ssh/authorized_keys` on the host with this in front, all on one line:

```
restrict,pty,command="/usr/local/bin/tetron-wm attach -r --as Anna" ssh-ed25519 AAAA... anna
```

- `command=` runs this and nothing else, whatever the other side asks for. They connect with plain `ssh user@host`. `command -v tetron-wm` prints the path to write here.
- `restrict` turns off everything else ssh offers, such as port forwarding ([sshd manual, authorized_keys](https://man.openbsd.org/sshd#AUTHORIZED_KEYS_FILE_FORMAT)).
- `pty` allows a terminal again, which tetron-wm needs.
- The name comes from the host here, so the guest can not choose another one.

Delete the line to end the access. That does not end a visit that is going on; remove the guest in the menu for that.

## Before you share

- Everybody who watches sees everything on the desktop, including text in terminals and notifications. Close or minimize what they should not see.
- Whoever has control works as your user: they can open files, use the clipboard history and run commands. Give control only to people you would give your keyboard to.
- With a normal key the name and address in the marker are only what the other side says. With a limited key the name is the one you wrote.

## If it does not work

- **"nobody uses this session at the moment"**: guests need a host. Start `tetron-wm` first.
- **"the running session is older than this program"**: run `tetron-wm reload` on the host.
- **The other terminal ends instead of watching**: `attach -d` does that, use `attach -c`. If it ends with `-c` too, it was opened with a version before 0.15.57: start `tetron-wm` there again.
