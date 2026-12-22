# nirufm-shthumbs

Fills freedesktop **shared thumbnail repositories** for a photo tree, so that
NIRUFM (or any file manager that reads them) shows thumbnails of photos on a
network share at once, instead of every computer reading every full photo
over the network to make its own.

For each picture `DIR/NAME` (JPEG, PNG, GIF, TIFF, WebP) it writes

    DIR/.sh_thumbnails/normal/MD5(NAME).png     128 px on the long edge
    DIR/.sh_thumbnails/large/MD5(NAME).png      256 px
    DIR/.sh_thumbnails/x-large/MD5(NAME).png    512 px

where `MD5(NAME)` is the MD5 of the bare file name, as hex. The EXIF
orientation is applied and small pictures are never enlarged. Each PNG
carries `Thumb::URI` (the file name), `Thumb::MTime`, `Thumb::Size`,
`Thumb::Mimetype`, `Thumb::Image::Width`/`Height` and `Software`
(Thumbnail Managing Standard 0.9, "Shared thumbnail repositories").

A thumbnail whose `Thumb::MTime` matches the picture is kept, so a nightly run
only makes what is new; thumbnails of pictures that are gone are removed
(`--no-prune` keeps them). JPEGs are decoded at 1/2, 1/4 or 1/8 size by DCT
scaling, several times faster than a full decode. A broken file is reported
and skipped.

    nirufm-shthumbs [--jobs N] [--sizes normal,large,x-large] [--no-prune] [--dry-run] [--progress] DIR...

`--jobs` defaults to 2: the tool runs on a quiet home server.

Build: `cargo build --release` in this folder (it is not part of the NIRUFM
build).

## nifelheim (the owner's media server)

`server/` holds the files as installed on nifelheim (Debian 13):

- `exports` (`/etc/exports`) and `nfs-nifelheim.conf`
  (`/etc/nfs.conf.d/nifelheim.conf`): NFSv4 only, read-only, every client user
  mapped to uid 1000, for 192.168.50.0/24 and the tailnet (100.64.0.0/10);
  `/srv/export` is the NFSv4 root (`fsid=0`), so clients mount `nifelheim:/`.
  rpcbind and rpc-statd are masked; nftables opens TCP 2049 from the LAN and
  tailscale0 only.
- `nifel-media` (`/usr/local/sbin`) and `nifel-media.service`: after each
  successful nightly backup (`nifel-pull.service` has
  `OnSuccess=nifel-media.service`, `nifel-pull-media.conf`), `/srv/export/{photos,music,mp3}`
  is brought in step with the newest backup snapshot by `rsync --link-dest`
  into a persistent hard-link mirror, then this tool fills the thumbnails.

Why a mirror and not the snapshot itself: the backup makes a new dated
directory tree every night and moves the `latest` link. An export of
`latest` would leave clients on the old tree (or with stale handles) after
the switch, and the snapshots must not collect thumbnails. The mirror's
directories live on, so NFS clients never see a switch: unchanged files stay
the same inodes, new and changed ones appear one at a time, each atomically.
Files cost no space (hard links into the backup); the thumbnails (about
21 GB for 48,000 photos, most of it x-large) live only in the mirror.
`.sh_thumbnails` is excluded from the mirror's rsync, so `--delete` never
touches it.

The service runs with 2 threads, `CPUQuota=200%`, Nice 19 and idle IO
priority: the Mac mini sits in a living room and must stay silent.
