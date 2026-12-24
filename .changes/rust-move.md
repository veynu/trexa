---
"trexa": minor:feat
---

Add `FastList::move_to_front`, `move_to_back`, `move_before`, and `move_after` to reorder elements in O(1) time without invalidating any keys. The methods return `false` for invalid keys and `true` when the element is already in place.
