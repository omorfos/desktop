### The words of the boxes that ask for a password or a passphrase, in
### English, which every other language falls back on a message at a time
### (ADR 79). What polkit asks for is polkit's, in the language it speaks.

# The administrator's password, asked for polkit.
polkit-heading = Authentication is required
polkit-go = Authenticate
# The password typed did not work, and the user may try again.
polkit-wrong = That did not work. Try again.

# A passphrase GnuPG asks for, of a key; a new one; and the new one again.
passphrase-heading = GnuPG asks for the passphrase of a key
passphrase-go = Unlock
new-heading = GnuPG asks for a new passphrase for a key
new-go = Go on
again-heading = Type the new passphrase again
again-go = Set
# The key, by its $fingerprint, as GnuPG lists it.
fingerprint = Fingerprint { $fingerprint }
# A key GnuPG gives no name.
unnamed = A key GnuPG does not name
# The passphrase GnuPG was given was not right.
not-right = That passphrase was not right.
# The two typings of a new passphrase did not match.
not-same = The two were not the same.
# Caps Lock is on while typing a secret.
caps-lock = Caps Lock is on
# What the user can check to tell this sealed box from a fake (ADR 119).
real-note = Everything else is dimmed; Super does nothing.
# What pressing Escape does, shown beside the buttons with $key drawn as a key (ADR 119).
esc-cancels = { $key } cancels

# What the field is, where PAM asks for $user's password.
password-for = Password for { $user }
# The same, when $user is not the person at the keyboard (ADR 119).
password-for-other = Password for { $user } (another account)
# Button that switches to the next administrator polkit allows to answer (ADR 119).
switch-user = Switch user
# What the eye beside the field does when pressed.
show-password = Show the password
hide-password = Hide the password
cancel = Cancel
