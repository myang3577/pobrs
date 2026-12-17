# Geist fonts

The upright fonts use the same releases as Fontsource 5.3.1.

- Geist 1.800, weights 400, 500, and 600. [Google Fonts source][geist]
- Geist Mono 1.701, weights 400 and 500. [Google Fonts source][mono]

The TrueType files are static instances of the variable source fonts. Generate each weight with
`fonttools varLib.instancer --update-name-table SOURCE.ttf wght=WEIGHT -o OUTPUT.ttf`.
Both families use the included SIL Open Font License.

[geist]: https://github.com/google/fonts/tree/87a44ad3d4535f7b3a5a715a08e8944f144afd06/ofl/geist
[mono]: https://github.com/google/fonts/tree/9e25e2ba265e5298f70f6182dd4e8a3ebf1b9123/ofl/geistmono
