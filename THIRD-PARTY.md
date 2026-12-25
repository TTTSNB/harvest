# Third-party material

## BIP-39 English word list

`crates/core/src/bip39-english.txt`, unchanged, from
<https://github.com/bitcoin/bips/blob/master/bip-0039/english.txt>.
BIP-39 is by Marek Palatinus, Pavol Rusnak, Aaron Voisine and Sean Bowe, under the MIT license:

> Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
> associated documentation files (the "Software"), to deal in the Software without restriction,
> including without limitation the rights to use, copy, modify, merge, publish, distribute,
> sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is
> furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all copies or
> substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT
> NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
> NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM,
> DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
> OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## Records libraries

Rust crates the records engine is built from, unchanged, from crates.io:

- `oxigraph` 0.5.14, by Tpt, MIT or Apache-2.0, <https://github.com/oxigraph/oxigraph>.
- `regex` 1, by The Rust Project Developers and Andrew Gallant, MIT or Apache-2.0,
  <https://github.com/rust-lang/regex>.
- `shacl-rust` 0.2.12, <https://github.com/ensaremirerol/shacl-rust>, under the MIT license:

> MIT License
>
> Copyright (c) 2026 Ensar Emir EROL
>
> Permission is hereby granted, free of charge, to any person obtaining a copy
> of this software and associated documentation files (the "Software"), to deal
> in the Software without restriction, including without limitation the rights
> to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
> copies of the Software, and to permit persons to whom the Software is
> furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all
> copies or substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
> IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
> FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
> AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
> LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
> OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
> SOFTWARE.

## Workbook reader crates

Added by `crates/core` to read `.xlsx` files, unchanged from crates.io. Licences as each crate
states them; their texts are in the crate sources.

| Crate | Licence |
|---|---|
| `calamine`, by Johann Tuffe, <https://github.com/tafia/calamine> | MIT |
| `atoi_simd`, `debug_unsafe`, `rustversion`, `fast-float2`, `flate2`, `crc32fast`, `bumpalo`, `hashbrown`, `simdutf8`, `typed-path`, `web-time`, `windows-sys`, `windows-link` | MIT or Apache-2.0 |
| `codepage`, `indexmap`, `equivalent`, `uuid`, `multiversion_no_op` | Apache-2.0 or MIT |
| `core_detect` | MIT or Apache-2.0 |
| `encoding_rs` | (Apache-2.0 or MIT) and BSD-3-Clause |
| `zip`, `cfb`, `simd-adler32` | MIT |
| `fnv` | Apache-2.0 or MIT |
| `constant_time_eq` | CC0-1.0, MIT-0 or Apache-2.0 |
| `zlib-rs` | Zlib |
| `zopfli` | Apache-2.0 |

## Workbook writer crate

Added by `crates/core` to write the workbook for the accountant (`docs/specs/W3-export.md` section 3),
unchanged from crates.io, without its optional features. It brings no crate that the reader above
does not already have: its one dependency is `zip`.

| Crate | Licence |
|---|---|
| `rust_xlsxwriter` 0.107.0, by John McNamara, <https://github.com/jmcnamara/rust_xlsxwriter> | MIT or Apache-2.0 |

## Updater crates

Added by `crates/update` to the Windows build, unchanged from crates.io. Licences as each crate
states them; their texts are in the crate sources.

| Crate | Licence |
|---|---|
| `ureq`, `ureq-proto`, `utf8-zero`, `http`, `httparse`, `percent-encoding`, `log`, `base64` | MIT or Apache-2.0 |
| `bytes` | MIT |
| `native-tls`, `rustls-pki-types`, `der`, `pem-rfc7468`, `base64ct`, `zeroize`, `semver` | MIT or Apache-2.0 |
| `schannel`, `minisign-verify` | MIT |
| `sha2` with `digest`, `block-buffer`, `crypto-common`, `cpufeatures`, `cfg-if`, `typenum` | MIT or Apache-2.0 |
| `generic-array` | MIT |
| `serde_json`, `serde_core`, `itoa` | MIT or Apache-2.0 |
| `zmij` | MIT |
| `memchr` | Unlicense or MIT |

On Windows, TLS is done by the system itself (SChannel) with the certificates Windows trusts.

## Fonts

Built into the app, taken unchanged from the `@fontsource` packages:

- Federo. Copyright (c) 2011 by Olexa M. Volochay | Cyreal.org. All rights reserved.
- Inter. Copyright 2016 The Inter Project Authors (<https://github.com/rsms/inter>).
- IBM Plex Mono. Copyright 2017 IBM Corp. All rights reserved.

Each is licensed under the SIL Open Font License, Version 1.1:

```
-----------------------------------------------------------
SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007
-----------------------------------------------------------

PREAMBLE
The goals of the Open Font License (OFL) are to stimulate worldwide
development of collaborative font projects, to support the font creation
efforts of academic and linguistic communities, and to provide a free and
open framework in which fonts may be shared and improved in partnership
with others.

The OFL allows the licensed fonts to be used, studied, modified and
redistributed freely as long as they are not sold by themselves. The
fonts, including any derivative works, can be bundled, embedded,
redistributed and/or sold with any software provided that any reserved
names are not used by derivative works. The fonts and derivatives,
however, cannot be released under any other type of license. The
requirement for fonts to remain under this license does not apply
to any document created using the fonts or their derivatives.

DEFINITIONS
"Font Software" refers to the set of files released by the Copyright
Holder(s) under this license and clearly marked as such. This may
include source files, build scripts and documentation.

"Reserved Font Name" refers to any names specified as such after the
copyright statement(s).

"Original Version" refers to the collection of Font Software components as
distributed by the Copyright Holder(s).

"Modified Version" refers to any derivative made by adding to, deleting,
or substituting -- in part or in whole -- any of the components of the
Original Version, by changing formats or by porting the Font Software to a
new environment.

"Author" refers to any designer, engineer, programmer, technical
writer or other person who contributed to the Font Software.

PERMISSION & CONDITIONS
Permission is hereby granted, free of charge, to any person obtaining
a copy of the Font Software, to use, study, copy, merge, embed, modify,
redistribute, and sell modified and unmodified copies of the Font
Software, subject to the following conditions:

1) Neither the Font Software nor any of its individual components,
in Original or Modified Versions, may be sold by itself.

2) Original or Modified Versions of the Font Software may be bundled,
redistributed and/or sold with any software, provided that each copy
contains the above copyright notice and this license. These can be
included either as stand-alone text files, human-readable headers or
in the appropriate machine-readable metadata fields within text or
binary files as long as those fields can be easily viewed by the user.

3) No Modified Version of the Font Software may use the Reserved Font
Name(s) unless explicit written permission is granted by the corresponding
Copyright Holder. This restriction only applies to the primary font name as
presented to the users.

4) The name(s) of the Copyright Holder(s) or the Author(s) of the Font
Software shall not be used to promote, endorse or advertise any
Modified Version, except to acknowledge the contribution(s) of the
Copyright Holder(s) and the Author(s) or with their explicit written
permission.

5) The Font Software, modified or unmodified, in part or in whole,
must be distributed entirely under this license, and must not be
distributed under any other license. The requirement for fonts to
remain under this license does not apply to any document created
using the Font Software.

TERMINATION
This license becomes null and void if any of the above conditions are
not met.

DISCLAIMER
THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL THE
COPYRIGHT HOLDER BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM
OTHER DEALINGS IN THE FONT SOFTWARE.
```

## Artwork

Alphonse Mucha, *The Seasons* (1896), public domain, from Wikimedia Commons:
`docs/design/redesign/art/`, and cropped in `app/src/art/`.
