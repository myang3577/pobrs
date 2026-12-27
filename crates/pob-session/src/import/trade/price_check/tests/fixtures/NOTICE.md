# Item text notice

The item texts of the price check tests come from these sources. The names, the texts, and the
mods of the items belong to Grinding Gear Games.

## Exiled Exchange 2

Each file in `poe2/` is an item text of `renderer/specs/Parser/items.ts` of `Exiled-Exchange-2` at
commit `a025aebee21c7cda8076186806df482bba791204`. `gem.txt` has an added `Item Class` line.

```text
Copyright (c) 2020 Alexander Drozdov

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Path of Building Community

`poe1/cluster_jewel.txt` is an item text of `spec/System/TestItemParse_spec.lua` of
`PathOfBuilding`, without the line `Intangibility: 5%`.

```text
Copyright (c) 2016 David Gowor

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## The trade site

`poe1/rare_ring.txt` is the text that the trade site has for a listing. The game adds the mark
`(implicit)`, so the file has it too.

## Not from the game

Every other file in `poe1/` is written by hand after the documented format of the game. No game
made these texts, and their values can be impossible:

- `base.txt`
- `divination_card.txt`
- `gem.txt`, `gem_transfigured.txt`, `gem_vaal.txt`, and `gem_vaal_transfigured.txt`
- `map.txt`, `map_blighted.txt`, and `map_vaal_temple.txt`
- `rare_bow.txt` and `rare_gloves.txt`
- `unidentified.txt`
- `unique_belt.txt` and `unique_body_armour.txt`
