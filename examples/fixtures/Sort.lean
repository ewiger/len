/-! The term recorded for `SortProved` in examples/formal/sorting-program.len.

The claim is a type, and `sort` is a term of it: a sorting function together
with the proof that its output sorts its input. -/

/-- The list is in non-decreasing order. -/
def Sorted : List Int → Prop
  | [] => True
  | [_] => True
  | a :: b :: rest => a ≤ b ∧ Sorted (b :: rest)

/-- `o` sorts `i`: it is in order and has the same elements. -/
def Sorts (i o : List Int) : Prop := Sorted o ∧ List.Perm o i

def place (x : Int) : List Int → List Int
  | [] => [x]
  | y :: rest => if x ≤ y then x :: y :: rest else y :: place x rest

theorem place_perm (x : Int) (l : List Int) : List.Perm (place x l) (x :: l) := by
  induction l with
  | nil => exact List.Perm.refl _
  | cons y rest ih =>
    unfold place
    split
    · exact List.Perm.refl _
    · exact List.Perm.trans (List.Perm.cons y ih) (List.Perm.swap x y rest)

theorem place_sorted (x : Int) (l : List Int) (h : Sorted l) : Sorted (place x l) := by
  induction l with
  | nil => simp [place, Sorted]
  | cons y rest ih =>
    unfold place
    split
    · exact ⟨by assumption, h⟩
    · rename_i hxy
      have hyx : y ≤ x := by omega
      cases rest with
      | nil => simp [place, Sorted, hyx]
      | cons z rest' =>
        have hrest : Sorted (z :: rest') := h.2
        have ih' := ih hrest
        unfold place at ih' ⊢
        split
        · exact ⟨hyx, by assumption, hrest⟩
        · rename_i hxz
          simp only [hxz, ite_false] at ih'
          exact ⟨h.1, ih'⟩

/-- The claim as a type: every input has an output that sorts it.
    The term is the program and its proof in one. -/
def sort : (i : List Int) → { o : List Int // Sorts i o }
  | [] => ⟨[], trivial, List.Perm.refl _⟩
  | x :: rest =>
    let ⟨o, hs, hp⟩ := sort rest
    ⟨place x o, place_sorted x o hs,
      List.Perm.trans (place_perm x o) (List.Perm.cons x hp)⟩

/-- The instance, by computation: running the term is the proof. -/
example : (sort [3, 1, 2]).val = [1, 2, 3] := by decide

