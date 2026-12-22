# A single brand section keeps its styles in folio

2026-12-22.

`brandforge book --folio` scopes its CSS under `.bk-book`, which only the fragment's outer section carried. An include
that names single sections (`- include: {id: brand, sections: [brand-colours]}`) copies them without the outer one, so
no rule applied. Every section with an id now carries `class="bk-book"`. Rebuild the folio pair to get it.
