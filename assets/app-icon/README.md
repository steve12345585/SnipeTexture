# SnipeTexture app icon

The SnipeTexture tile from the Snipe brand pass (`SNIPEtexture-icon.png` master).
`snipetexture.svg` / `snipetexture-small.svg` are vector traces of the raster master; the PNGs,
`.ico`, `.icns` and hicolor entries are rendered from the same art. The upstream engraved-zebra
art was replaced during the fork so no upstream-derived icon ships.

## Files

| File | What | Used by |
|---|---|---|
| `snipetexture.svg` | master vector trace | source for derived files |
| `snipetexture-small.svg` | lighter variant | `hicolor/scalable` |
| `snipetexture-1024.png` | full tile, 1024 px | docs, store listings |
| `hicolor/<size>/apps/com.snipebrowser.snipetexture.png` | 16-512 px PNGs | Linux packages; 256 px is the runtime window icon |
| `snipetexture.ico` | Windows icon (16-256 px) | embedded in the `.exe` |
| `snipetexture.icns` | macOS icon | the `.app` bundle |
| `snipetexture-nightly*` + `nightly/<size>.png` | Nightly variants | nightly builds |
