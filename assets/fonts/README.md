# Drape fonts

These TrueType files are English UI subsets of [Geist Sans and Geist Mono](https://github.com/vercel/geist-font/tree/d07fbc10040381664adb11ca590ba9402ee1914c/fonts) by the Geist Project Authors. The original license is in [OFL.txt](OFL.txt) and embedded in the Windows executable as the GEIST_LICENSE resource. The app loads the files into a private GDI+ collection.

## Rebuilding the subsets

Only font maintenance requires Python and FontTools 4.69.1. Check out the linked revision of the font repository. Run the following from Drape with `$source` pointing to that checkout. Copy the upstream OFL file unchanged.

```powershell
foreach ($name in 'Geist-Regular','Geist-Medium','Geist-SemiBold','GeistMono-Medium') {
    $family = $name.Split('-')[0]
    $chars = if ($family -eq 'GeistMono') { 'U+0020-007E,U+00B7' } else {
        'U+0020-007E,U+00A0,U+00A9,U+00B7,U+2013-2014,U+2018-201D,U+2026'
    }
    python -m fontTools.subset "$source/fonts/$family/ttf/$name.ttf" `
        "--output-file=assets/fonts/$name.ttf" "--unicodes=$chars" `
        '--no-hinting' '--name-IDs=*' '--layout-features=kern,liga,clig,ccmp' '--no-recalc-timestamp'
}
```

Keep the glyph list in sync with translations or new text. Windows supplies the icons.
