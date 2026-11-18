# Raw hex normalization

Hex fields in exported JSON are raw bytes, not encrypted data. The decoder in
`src/engine/assets/raw_decode.rs` performs structural normalization, not semantic
interpretation.

## `DecodedRaw.kind`

| kind | Meaning |
|---|---|
| `byte` | One byte; value in `byte`. |
| `scalar` | Four bytes; both `u32` and `f32` candidates, `preferred = ambiguous` without field context. |
| `ascii` | A plain ASCII string or a length-prefixed ASCII string; value in `ascii`. |
| `tlv` | Strict Triumph container: `tlv_count` equals the number of `elements`. |
| `words` | Raw 4-byte groups without a valid TLV structure. |
| `unknown` | Too short or unrecognized. |

Mechanical views (`u32s`, `f32s`, `words`, `nested`) remain for compatibility.
They are also grouped under `mechanical`.

## Strict TLV rules

A blob is TLV only when:

- the declared count from the control byte equals `elements.len()`;
- all element offsets are inside the payload;
- all elements together consume the whole payload;
- recursion is limited to depth 4.

Length-prefixed strings inside an element are decoded as `kind = ascii`, e.g.
`0A0000005B31363032305D305C30` → `[16020]0\0`.

## Known ambiguity

`00000040` can be `u32 1073741824` or `f32 2.0`; `01010000` can be flags or a
one-element TLV. Without the owning field there is no safe choice, so the
decoder reports both candidates and does not guess.
