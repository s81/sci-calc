"""The "Sci language" tab of the calculator: an editor, a Run button and output."""

import os
import sys
import threading

import gi

gi.require_version("Gtk", "3.0")
from gi.repository import GLib, Gtk  # noqa: E402

import sci  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
EXAMPLES = ("examples.sci", "complex.sci", "special.sci")
LIMIT = 100_000  # most characters of output kept from one run

STARTER = """# Type Sci code here, then press Run or Ctrl+Enter.
f(z) = z^2 + 2z + 5
print("roots:", roots([1, 2, 5]))
print("check:", roots([1, 2, 5]) |> map(f))
sqrt(-16)
"""


class SciPanel(Gtk.Box):
    def __init__(self, window, last_answer):
        super().__init__(orientation=Gtk.Orientation.VERTICAL, spacing=8, margin=12)
        self.window, self.last_answer = window, last_answer
        self.worker, self.chunks, self.size = None, [], 0
        self.lock = threading.Lock()
        self.scope = sci.new_scope(self.write)
        sys.setrecursionlimit(20_000)

        bar = Gtk.Box(spacing=6)
        self.pack_start(bar, False, False, 0)
        self.run_button = self.add_button(bar, "Run", self.run, "equals")
        self.stop_button = self.add_button(bar, "Stop", self.stop, "clear")
        self.reset_button = self.add_button(bar, "Reset", self.reset)
        self.add_button(bar, "Open", self.open_file)
        self.add_button(bar, "Save", self.save_file)
        self.examples = Gtk.ComboBoxText()
        self.examples.append_text("Examples")
        for name in EXAMPLES:
            self.examples.append_text(name)
        self.examples.set_active(0)
        self.examples.connect("changed", self.on_example)
        bar.pack_end(self.examples, False, False, 0)
        self.stop_button.set_sensitive(False)

        panes = Gtk.Paned(orientation=Gtk.Orientation.VERTICAL, wide_handle=True)
        self.pack_start(panes, True, True, 0)
        self.editor = Gtk.TextView(monospace=True, left_margin=8, top_margin=8)
        self.output = Gtk.TextView(monospace=True, left_margin=8, top_margin=8,
                                   editable=False, wrap_mode=Gtk.WrapMode.WORD_CHAR)
        for view, height in ((self.editor, 300), (self.output, 180)):
            scroller = Gtk.ScrolledWindow()
            scroller.set_size_request(-1, 100)
            scroller.add(view)
            if view is self.editor:
                scroller.set_size_request(-1, height)
                panes.pack1(scroller, True, False)
            else:
                panes.pack2(scroller, True, False)
        self.set_code(STARTER)

        hint = Gtk.Label(label="Angles are in radians. 'ans' is the calculator's last result.",
                         xalign=0, name="hint")
        hint.set_ellipsize(3)
        self.pack_start(hint, False, False, 0)

    def add_button(self, bar, label, action, style=None):
        button = Gtk.Button(label=label)
        if style:
            button.get_style_context().add_class(style)
        button.connect("clicked", lambda *_: action())
        bar.pack_start(button, False, False, 0)
        return button

    # --- text

    def code(self):
        buffer = self.editor.get_buffer()
        return buffer.get_text(buffer.get_start_iter(), buffer.get_end_iter(), True)

    def set_code(self, text):
        buffer = self.editor.get_buffer()
        buffer.set_text(text)
        buffer.set_modified(False)

    def write(self, line):
        """Collect output. Safe to call from the worker thread."""
        with self.lock:
            if self.size < LIMIT:
                line = line[:LIMIT - self.size]
                self.chunks.append(line + "\n")
                self.size += len(line) + 1
                if self.size >= LIMIT:
                    self.chunks.append("... output cut off ...\n")

    def flush(self):
        with self.lock:
            text, self.chunks = "".join(self.chunks), []
        if text:
            buffer = self.output.get_buffer()
            buffer.insert(buffer.get_end_iter(), text)
            # scrolling to a mark waits until the new lines have been laid out
            mark = buffer.create_mark(None, buffer.get_end_iter(), False)
            self.output.scroll_mark_onscreen(mark)
            buffer.delete_mark(mark)

    # --- running (in a thread, so the window stays responsive and Stop works)

    def run(self):
        if self.worker:
            return
        self.output.get_buffer().set_text("")
        self.chunks, self.size = [], 0
        sci.STOP[0] = False
        self.scope.values["ans"] = sci.clean(self.last_answer(), 1e-15)
        self.set_running(True)
        threading.stack_size(64 * 1024 * 1024)  # room for deep recursion
        self.worker = threading.Thread(target=self.work, args=(self.code(),), daemon=True)
        self.worker.start()
        threading.stack_size(0)
        GLib.timeout_add(50, self.poll)

    def work(self, source):
        try:
            sci.run(source, self.scope, lambda value: self.write(sci.show(value)))
        except sci.SciError as error:
            with self.lock:   # errors are shown even when output was cut off
                self.chunks.append(f"error: {error}\n")
        except Exception as error:  # never lose a failure silently
            with self.lock:
                self.chunks.append(f"internal error: {error!r}\n")

    def poll(self):
        running = self.worker.is_alive()
        self.flush()
        if running:
            return True
        self.worker = None
        self.set_running(False)
        if not self.output.get_buffer().get_char_count():
            self.write("done (nothing to show)")
            self.flush()
        return False

    def set_running(self, running):
        self.run_button.set_sensitive(not running)
        self.reset_button.set_sensitive(not running)
        self.stop_button.set_sensitive(running)

    def stop(self):
        sci.STOP[0] = True

    def reset(self):
        self.scope = sci.new_scope(self.write)
        self.output.get_buffer().set_text("Variables cleared.\n")

    # --- files

    def may_replace(self):
        if not self.editor.get_buffer().get_modified():
            return True
        dialog = Gtk.MessageDialog(
            transient_for=self.window, modal=True, buttons=Gtk.ButtonsType.OK_CANCEL,
            text="Replace your unsaved code?")
        answer = dialog.run()
        dialog.destroy()
        return answer == Gtk.ResponseType.OK

    def load(self, path):
        try:
            with open(path, encoding="utf-8") as handle:
                self.set_code(handle.read())
        except (OSError, UnicodeError) as error:
            self.output.get_buffer().set_text(f"error: {error}\n")

    def on_example(self, combo):
        if combo.get_active() > 0:
            if self.may_replace():
                self.load(os.path.join(HERE, combo.get_active_text()))
            combo.set_active(0)

    def choose(self, title, action):
        dialog = Gtk.FileChooserNative.new(title, self.window, action, None, None)
        dialog.set_current_folder(HERE)
        if action == Gtk.FileChooserAction.SAVE:
            dialog.set_do_overwrite_confirmation(True)
            dialog.set_current_name("script.sci")
        accepted = dialog.run() == Gtk.ResponseType.ACCEPT
        path = dialog.get_filename() if accepted else None
        dialog.destroy()
        return path

    def open_file(self):
        if self.may_replace():
            path = self.choose("Open script", Gtk.FileChooserAction.OPEN)
            if path:
                self.load(path)

    def save_file(self):
        path = self.choose("Save script", Gtk.FileChooserAction.SAVE)
        if not path:
            return
        try:
            with open(path, "w", encoding="utf-8") as handle:
                handle.write(self.code())
            self.editor.get_buffer().set_modified(False)
            self.output.get_buffer().set_text(f"Saved {path}\n")
        except OSError as error:
            self.output.get_buffer().set_text(f"error: {error}\n")
