# Sandeviscam

![Slow time](store/screenshots/1-slow.png) ![Start](store/screenshots/2-start.png)

A slow-motion camera for the M5Stack [CardputerZero](https://docs.m5stack.com/en/CardputerZero). Everything that moves leaves a rainbow trail of itself. Slow time down, then race back into the live picture.

[Video on a real CardputerZero](https://github.com/sl01220/packages/releases/download/demo-videos/sandeviscam-on-cardputerzero.mp4) (24 s, no sound)

*An unofficial fan project, inspired by the Sandevistan in Cyberpunk: Edgerunners. Not made or endorsed by CD PROJEKT RED or Studio Trigger. The pictures show the real app with a drawn test scene in front of it.*

## Use

1. Stand the device up so it does not move, press **OK** and step out of view for a few seconds. It learns the empty room.
2. You are live. **OK** slows time to about a third and brings out the trail.
3. **OK** again speeds up, runs through what it missed and slides back into the live picture.

**R** learns a new room, **Esc** quits. Good light helps. Mirrors, shiny things and strong shadows can leave marks.

Nothing is saved or sent. In slow motion the pictures wait in a file in `~/.cache` that is deleted the moment it is opened, so it is gone when the app closes. No network, no root.

## How it works

- `src/fx.rs`: remembers the empty room, follows its brightness, and finds the blocks and pixels that differ from it. Shadows and reflections are mostly told apart from real things. Each time something has moved a little, a copy of it joins the trail (36 at most). Copies are drawn front to back on three cores.
- `src/main.rs`: the camera (`rpicam-vid`, about 50 to 67 pictures a second), the store of slow time, and the way back to now.
- `src/drm.rs`: the screen. The panel repaints along its long side and gives no signal for it, so a picture sent row by row shows a slanted break. This sends ten strips along the repaint, from memory the processor may cache: 20 ms a picture instead of 26, and far fewer breaks. Falls back to the framebuffer.
- `rpicam-vid` loads about 280 MB of plugins by default. Pointing `--preview-libs`, `--encoder-libs` and `--post-process-libs` at an empty folder cut its first start from 6.6 s to 1.8 s here.

## Build

Rust only, on an x86-64 Linux PC:

```sh
rustup target add aarch64-unknown-linux-musl
./cross.sh && ./build-deb.sh
```

`cargo test` runs the tests. `sandeviscam --ui SCENE.yuv PREFIX` draws every screen over a raw 320x180 yuv420p clip.

## Licence

MIT. The Kanit font is under the [OFL](LICENSES/kanit-OFL.txt).

Written with the help of [Claude Code](https://claude.com/claude-code).
