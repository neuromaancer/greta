"""Understands which category a language model means before it has said all of it."""

ENOUGH = 4  # letters: a first word such as `Categorie` is no category, though one begins with its first letter too


def letters(text):
    return "".join(filter(str.isalnum, text)).casefold()


def clear_intent(pieces, categories):
    """Reads the model's answer, `pieces`, until only one of `categories` begins like it, and returns that one.
    An answer that begins like none of them is read to its end and returned as it is."""
    said = ""
    for piece in pieces:
        said += piece
        begun = letters(said)
        if len(begun) >= ENOUGH:
            possible = [category for category in categories if letters(category).startswith(begun)]
            if len(possible) == 1:
                return possible[0]
    return said
