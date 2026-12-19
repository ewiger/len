namespace Modal

abbrev Service := Nat

/-- A service is up when its number is positive. -/
def up (s : Service) : Prop :=
  0 < s

/-- Not refuted. -/
def Possibly (p : Prop) : Prop :=
  ¬¬p

def Necessarily (p : Prop) : Prop :=
  p

end Modal
