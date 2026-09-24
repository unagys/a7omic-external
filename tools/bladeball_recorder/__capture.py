"""Input transitions across capture pauses and character replacement."""


class InputEdges:
    def __init__(self):
        self.scope = None
        self.previous = set()
        self.held_on_resume = set()

    def observe(self, active, model, keys):
        scope = model if active else None
        current = set(keys) if active else set()
        changed = scope != self.scope
        if changed:
            self.held_on_resume = current.copy()
        self.held_on_resume.intersection_update(current)
        current -= self.held_on_resume
        edges = []
        if active and not changed:
            edges = [(key, key in current) for key in sorted(current ^ self.previous)]
        self.scope = scope
        self.previous = current
        return changed, edges
