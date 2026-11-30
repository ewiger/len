namespace Intervals

abbrev Number := Nat

structure Interval where
  lower : Number
  upper : Number

def contains (i : Interval) (x : Number) : Prop :=
  i.lower ≤ x ∧ x ≤ i.upper

def subset (a b : Interval) : Prop :=
  b.lower ≤ a.lower ∧ a.upper ≤ b.upper

def lessEqual (a b : Number) : Prop :=
  a ≤ b

end Intervals
