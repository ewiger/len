intro h
obtain ⟨x, ⟨_, h1⟩, ⟨h2, _⟩⟩ := h ⟨0, 0⟩ ⟨1, 1⟩
exact absurd (Nat.le_trans h2 h1) (by decide)
