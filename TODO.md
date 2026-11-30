# To-Do's List

## General

- [ ] Add more parse actions.
    - [ ] Host.
        - [x] 0x73
        - [x] 0x211
        - [x] 0x88
        - [x] 0x95
        - [x] Checked against a live capture: 0x91, 0x9e, 0xa0, 0xa1,
          0xaa, 0xb0, 0xb1, 0xb4, 0xb5, 0xb6, 0xb7, 0xc4, 0xc6, 0xca,
          0x119, 0x195, 0x19a, 0x1c8, 0x1d7, 0x1d8, 0x1d9, 0x1da, 0x212,
          0x228.
        - [ ] 0x8000 (`00800400`): parsed as variable length, but the body
          is unknown.
        - [x] Read the text of the variable length packets 0xb4, 0xb7, 0x228
          and 0x8c (node) with `size: rest`.
        - [ ] Split the item list of 0xc6: it needs repeated structs.
        - [ ] 0x??
    - [ ] Node.
        - [x] 0x72
        - [x] 0x7e
        - [x] 0x96
        - [x] Checked against a live capture: 0x8c, 0xa7, 0xa9.
        - [ ] Check 0xb2 and 0xe4 against a live capture.
        - [ ] 0x??
