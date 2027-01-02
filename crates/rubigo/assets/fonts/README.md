# Bundled fonts

Barlow and Geist Mono use the SIL Open Font License. Fontin has its own license. The license file of
each family is in this directory.

- Barlow, weights 400, 500, and 600. [Google Fonts source][barlow]
- Barlow Semi Condensed, weight 600, for headings. [Google Fonts source][semi]
- Geist Mono 1.701, weights 400 and 500, for code and logs. [Google Fonts source][mono]
- Fontin SmallCaps by Jos Buivenga (exljbris), for the cards that are tooltips in the game.
  [Source][fontin]

The Barlow and Fontin files are unchanged copies. The Geist Mono files are static instances of the
variable source font. Generate each weight with
`fonttools varLib.instancer --update-name-table SOURCE.ttf wght=WEIGHT -o OUTPUT.ttf`.

[barlow]: https://github.com/google/fonts/tree/6d63f9ffb47704699f74fed2aa77f378bd908081/ofl/barlow
[semi]: https://github.com/google/fonts/tree/a04e6ec99c9aed70c07bcefd8ef4de8b17673cdc/ofl/barlowsemicondensed
[mono]: https://github.com/google/fonts/tree/9e25e2ba265e5298f70f6182dd4e8a3ebf1b9123/ofl/geistmono
[fontin]: https://www.exljbris.com/fontin.html
