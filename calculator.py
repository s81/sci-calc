#!/usr/bin/env python3
"""Scientific calculator with a GTK 3 window. Run: python3 calculator.py"""

import math
import re

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
from gi.repository import Gdk, Gtk  # noqa: E402

from sci_panel import SciPanel  # noqa: E402


# ---------------------------------------------------------------- math engine

TOKEN = re.compile(
    r"\s*(?:(?P<num>(?:\d+(?:\.\d*)?|\.\d+)(?:E[+-]?\d+)?)"
    r"|(?P<name>asin|acos|atan|sin|cos|tan|sqrt|log|ln|abs|mod|Ans|pi|π|e|√)"
    r"|(?P<op>[-+*/^()!%×÷−]))"
)
ALIASES = {"×": "*", "÷": "/", "−": "-", "π": "pi", "√": "sqrt"}
CONSTANTS = ("pi", "e", "Ans")
FUNCTIONS = ("sin", "cos", "tan", "asin", "acos", "atan", "sqrt", "log", "ln", "abs")


class CalcError(Exception):
    pass


def tokenize(text):
    tokens, pos, text = [], 0, text.rstrip()
    while pos < len(text):
        match = TOKEN.match(text, pos)
        if not match:
            raise CalcError("Unknown symbol")
        pos = match.end()
        if match["num"]:
            tokens.append(float(match["num"]))
        else:
            word = match["name"] or match["op"]
            tokens.append(ALIASES.get(word, word))
    return tokens


class Parser:
    """Recursive descent parser. Never calls eval()."""

    def __init__(self, tokens, degrees, ans):
        self.tokens, self.pos = tokens, 0
        self.degrees, self.ans = degrees, ans

    def peek(self):
        return self.tokens[self.pos] if self.pos < len(self.tokens) else None

    def take(self):
        token = self.peek()
        self.pos += 1
        return token

    def expression(self):
        value = self.term()
        while self.peek() in ("+", "-"):
            if self.take() == "+":
                value += self.term()
            else:
                value -= self.term()
        return value

    def term(self):
        value = self.unary()
        while True:
            token = self.peek()
            if token in ("*", "/", "mod"):
                self.take()
                other = self.unary()
                if token == "*":
                    value *= other
                elif other == 0:
                    raise CalcError("Cannot divide by zero")
                elif token == "/":
                    value /= other
                else:
                    value %= other
            elif isinstance(token, float) and isinstance(self.tokens[self.pos - 1], float):
                raise CalcError("Syntax error")  # e.g. 1..2
            elif isinstance(token, float) or token == "(" or token in CONSTANTS + FUNCTIONS:
                value *= self.unary()  # implicit multiply: 2π, 3(4+1)
            else:
                return value

    def unary(self):
        if self.peek() == "-":
            self.take()
            return -self.unary()
        if self.peek() == "+":
            self.take()
            return self.unary()
        return self.power()

    def power(self):
        value = self.postfix()
        if self.peek() == "^":
            self.take()
            return math.pow(value, self.unary())  # right associative
        return value

    def postfix(self):
        value = self.primary()
        while self.peek() in ("!", "%"):
            if self.take() == "%":
                value /= 100
            elif value < 0 or value != int(value):
                raise CalcError("Factorial needs a whole number ≥ 0")
            elif value > 170:
                raise CalcError("Number too large")
            else:
                value = float(math.factorial(int(value)))
        return value

    def primary(self):
        token = self.take()
        if isinstance(token, float):
            return token
        if token == "pi":
            return math.pi
        if token == "e":
            return math.e
        if token == "Ans":
            return self.ans
        if token == "(":
            value = self.expression()
            self.close()
            return value
        if token in FUNCTIONS:
            if self.peek() == "(":
                self.take()
                value = self.expression()
                self.close()
            else:
                value = self.unary()  # allows √9
            return self.apply(token, value)
        raise CalcError("Incomplete expression")

    def close(self):
        if self.peek() == ")":
            self.take()
        elif self.peek() is not None:  # missing ")" at the very end is fine
            raise CalcError("Missing )")

    def apply(self, name, x):
        if name in ("sin", "cos", "tan"):
            angle = math.radians(x) if self.degrees else x
            if name == "tan" and abs(math.cos(angle)) < 1e-15:
                raise CalcError("Undefined")
            result = getattr(math, name)(angle)
            return 0.0 if abs(result) < 1e-15 else result
        if name in ("asin", "acos", "atan"):
            result = getattr(math, name)(x)
            return math.degrees(result) if self.degrees else result
        table = {"sqrt": math.sqrt, "log": math.log10, "ln": math.log, "abs": abs}
        return table[name](x)


def evaluate(text, degrees=True, ans=0.0):
    try:
        parser = Parser(tokenize(text), degrees, ans)
        value = parser.expression()
        if parser.peek() is not None:
            raise CalcError("Syntax error")
    except ValueError:
        raise CalcError("Math domain error")
    except (OverflowError, RecursionError):
        raise CalcError("Number too large")
    if not math.isfinite(value):
        raise CalcError("Number too large")
    return value


def format_number(value):
    if value == 0:
        return "0"
    return format(value, ".12g").replace("e", "E")


# ------------------------------------------------------------------------ GUI

CSS = b"""
#main { background: #1e1f26; font-size: 17px; }
* { font-family: "Ubuntu"; font-weight: bold; }
#display, list label { font-family: "Ubuntu Mono"; }
#display { background: #14151a; color: #ffffff; font-size: 34px;
           border: none; border-radius: 8px; padding: 12px; }
#preview { color: #9aa0b4; font-size: 20px; }
#main button { background: #2e303b; color: #ffffff; border: none; box-shadow: none;
         text-shadow: none; border-radius: 8px; font-size: 22px; }
#main button:hover { background: #3d404f; }
#main button.func { background: #262833; color: #9ecbff; }
#main button.func:hover { background: #353849; }
#main button.op { background: #3a4a73; }
#main button.op:hover { background: #485c8f; }
#main button.clear { background: #8a3b46; }
#main button.clear:hover { background: #a54754; }
#main button.equals { background: #e08a2e; }
#main button.equals:hover { background: #f29c40; }
#main list, #main list row { background: #14151a; color: #d5d8e5; }
#main list row:hover { background: #262833; }
#heading { color: #9aa0b4; }
#main textview, #main textview text { background: #14151a; color: #e6e8f0;
    font-family: "Ubuntu Mono"; font-weight: normal; font-size: 17px; }
#main textview text selection { background: #3a4a73; }
#main stackswitcher button:checked { background: #e08a2e; }
#main combobox button { font-size: 17px; }
#main button:disabled { opacity: 0.4; }
#main paned > separator { background-color: #3d404f; background-image: none;
    min-height: 6px; }
#hint { color: #9aa0b4; font-size: 14px; }
"""

# Each entry: (label, text to insert or "@action", style class)
KEYS = [
    [("MC", "@mc", "func"), ("MR", "@mr", "func"), ("M+", "@madd", "func"),
     ("M−", "@msub", "func"), ("DEG", "@angle", "func")],
    [("sin", "sin(", "func"), ("cos", "cos(", "func"), ("tan", "tan(", "func"),
     ("log", "log(", "func"), ("ln", "ln(", "func")],
    [("sin⁻¹", "asin(", "func"), ("cos⁻¹", "acos(", "func"), ("tan⁻¹", "atan(", "func"),
     ("π", "π", "func"), ("e", "e", "func")],
    [("√", "√(", "func"), ("x²", "^2", "func"), ("xʸ", "^", "func"),
     ("n!", "!", "func"), ("1/x", "@inverse", "func")],
    [("C", "@clear", "clear"), ("⌫", "@back", "clear"), ("(", "(", "op"),
     (")", ")", "op"), ("÷", "÷", "op")],
    [("7", "7", ""), ("8", "8", ""), ("9", "9", ""), ("mod", " mod ", "op"), ("×", "×", "op")],
    [("4", "4", ""), ("5", "5", ""), ("6", "6", ""), ("%", "%", "op"), ("−", "−", "op")],
    [("1", "1", ""), ("2", "2", ""), ("3", "3", ""), ("±", "@negate", "op"), ("+", "+", "op")],
    [("0", "0", ""), (".", ".", ""), ("Ans", "Ans", ""), ("=", "@equals", "equals")],
]
CONTINUES = ("+", "-", "−", "*", "×", "/", "÷", "^", "%", "!", " mod ", "^2")


class Calculator(Gtk.Window):
    def __init__(self):
        super().__init__(title="Calculator", name="main")
        self.set_default_size(680, 680)
        self.degrees, self.ans, self.memory = True, 0.0, 0.0
        self.fresh = False  # True right after "=", so a new digit starts over

        provider = Gtk.CssProvider()
        provider.load_from_data(CSS)
        Gtk.StyleContext.add_provider_for_screen(
            Gdk.Screen.get_default(), provider, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)

        pages = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        self.add(pages)
        self.stack = Gtk.Stack()
        switcher = Gtk.StackSwitcher(stack=self.stack, halign=Gtk.Align.CENTER, margin_top=10)
        pages.pack_start(switcher, False, False, 0)
        pages.pack_start(self.stack, True, True, 0)

        root = Gtk.Box(spacing=12, margin=12)
        self.stack.add_titled(root, "calc", "Calculator")
        self.sci = SciPanel(self, lambda: self.ans)
        self.stack.add_titled(self.sci, "sci", "Sci language")
        self.stack.connect("notify::visible-child-name", self.on_page)

        left = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
        root.pack_start(left, True, True, 0)

        self.entry = Gtk.Entry(name="display", xalign=1, width_chars=18)
        self.entry.connect("changed", lambda *_: self.update_preview())
        left.pack_start(self.entry, False, False, 0)

        self.preview = Gtk.Label(name="preview", xalign=1)
        self.preview.set_ellipsize(3)  # cut long text at the end
        left.pack_start(self.preview, False, False, 0)

        grid = Gtk.Grid(row_spacing=6, column_spacing=6,
                        row_homogeneous=True, column_homogeneous=True)
        left.pack_start(grid, True, True, 0)
        for row, keys in enumerate(KEYS):
            column = 0
            for label, action, style in keys:
                button = Gtk.Button(label=label, can_focus=False)
                if style:
                    button.get_style_context().add_class(style)
                button.connect("clicked", self.on_button, action)
                width = 2 if action == "@equals" else 1
                grid.attach(button, column, row, width, 1)
                column += width
                if action == "@angle":
                    self.angle_button = button

        side = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
        side.set_size_request(200, -1)
        root.pack_start(side, False, True, 0)
        side.pack_start(Gtk.Label(label="History (click to reuse)", name="heading"),
                        False, False, 0)
        scroller = Gtk.ScrolledWindow()
        self.history = Gtk.ListBox(selection_mode=Gtk.SelectionMode.NONE)
        self.history.connect("row-activated", self.on_history)
        scroller.add(self.history)
        side.pack_start(scroller, True, True, 0)
        wipe = Gtk.Button(label="Clear history", can_focus=False)
        wipe.connect("clicked", lambda *_: [r.destroy() for r in self.history.get_children()])
        side.pack_start(wipe, False, False, 0)

        self.connect("key-press-event", self.on_key)
        self.entry.grab_focus()

    # --- editing

    def set_text(self, text):
        self.entry.set_text(text)
        self.entry.set_position(-1)

    def insert(self, text):
        if self.fresh:
            if text not in CONTINUES:
                self.set_text("")
            else:
                self.entry.set_position(-1)
            self.fresh = False
        self.entry.delete_selection()
        position = self.entry.get_position()
        self.entry.insert_text(text, position)
        self.entry.set_position(position + len(text))

    def backspace(self):
        self.fresh = False
        if self.entry.get_selection_bounds():
            self.entry.delete_selection()
            return
        position = self.entry.get_position()
        if position:
            self.entry.delete_text(position - 1, position)

    # --- calculating

    def value(self):
        return evaluate(self.entry.get_text(), self.degrees, self.ans)

    def update_preview(self):
        memory = f"M = {format_number(self.memory)}    " if self.memory else ""
        try:
            result = "= " + format_number(self.value()) if self.entry.get_text().strip() else ""
        except CalcError:
            result = ""
        self.preview.set_text(memory + result)

    def equals(self):
        text = self.entry.get_text().strip()
        if not text:
            return
        try:
            self.ans = self.value()
        except CalcError as error:
            self.preview.set_text(str(error))
            return
        result = format_number(self.ans)
        self.add_history(text, result)
        self.set_text(result)
        self.fresh = True

    def add_history(self, text, result):
        row = Gtk.ListBoxRow()
        row.result = result
        label = Gtk.Label(label=f"{text}\n= {result}", xalign=1, margin=6)
        label.set_line_wrap(True)
        label.set_line_wrap_mode(2)  # wrap anywhere
        label.set_max_width_chars(20)
        row.add(label)
        self.history.insert(row, 0)
        row.show_all()

    # --- events

    def on_page(self, *_):
        if self.stack.get_visible_child_name() == "sci":
            self.sci.editor.grab_focus()
        else:
            self.entry.grab_focus()

    def on_button(self, _button, action):
        if not action.startswith("@"):
            self.insert(action)
            return
        text = self.entry.get_text()
        if action == "@equals":
            self.equals()
        elif action == "@clear":
            self.fresh = False
            self.set_text("")
        elif action == "@back":
            self.backspace()
        elif action == "@inverse" and text:
            self.fresh = False
            self.set_text(f"1÷({text})")
        elif action == "@negate" and text:
            self.fresh = False
            wrapped = text.startswith("−(") and text.endswith(")")
            self.set_text(text[2:-1] if wrapped else f"−({text})")
        elif action == "@angle":
            self.degrees = not self.degrees
            self.angle_button.set_label("DEG" if self.degrees else "RAD")
            self.update_preview()
        elif action == "@mc":
            self.memory = 0.0
            self.update_preview()
        elif action == "@mr":
            number = format_number(self.memory)
            self.insert(f"({number})" if self.memory < 0 else number)
        elif action in ("@madd", "@msub") and text:
            try:
                amount = self.value()
            except CalcError as error:
                self.preview.set_text(str(error))
                return
            self.memory += amount if action == "@madd" else -amount
            self.fresh = True
            self.update_preview()

    def on_history(self, _list, row):
        number = row.result
        self.insert(f"({number})" if number.startswith("-") else number)

    def on_key(self, _window, event):
        key = Gdk.keyval_name(event.keyval)
        if self.stack.get_visible_child_name() == "sci":
            if event.state & Gdk.ModifierType.CONTROL_MASK and key in ("Return", "KP_Enter"):
                self.sci.run()
                return True
            return False  # normal typing in the editor
        if event.state & Gdk.ModifierType.CONTROL_MASK:
            return False  # keep copy, paste, select all
        if key in ("Return", "KP_Enter", "equal"):
            self.equals()
        elif key == "Escape":
            self.fresh = False
            self.set_text("")
        elif key in ("BackSpace", "Delete", "Left", "Right", "Home", "End"):
            self.fresh = False
            return False
        else:
            code = Gdk.keyval_to_unicode(event.keyval)
            if not code or not chr(code).isprintable():
                return False
            self.insert(chr(code))
        return True


def main():
    window = Calculator()
    window.connect("destroy", Gtk.main_quit)
    window.show_all()
    Gtk.main()


if __name__ == "__main__":
    main()
