"""Observe Panelope on gpu.sh's private 1920 × 1200 Mutter monitor."""

import time

import gi

gi.require_version("Gst", "1.0")
from gi.repository import GLib, Gst  # noqa: E402 - select the installed Gst API first


# 5 × 4 × 5 colors with room for JPEG and compositor rounding.
def color(index):
    return (32 + index % 5 * 44, 54 + index // 5 % 4 * 56, 50 + index // 20 * 44)


def identify(bgr):
    blue, green, red = bgr
    index = (
        round((red - 32) / 44)
        + 5 * round((green - 54) / 56)
        + 20 * round((blue - 50) / 44)
    )
    if 0 <= index < 100 and all(
        abs(actual - target) <= 6
        for actual, target in zip((red, green, blue), color(index))
    ):
        return index
    return None


def page_color(buffer):
    # Two points inside the page, away from the centered loading message.
    top = identify(buffer.extract_dup((1920 * 500 + 1100) * 4, 3))
    bottom = identify(buffer.extract_dup((1920 * 700 + 1100) * 4, 3))
    return top if top == bottom else None


def page_width(buffer):
    # The default viewport is centered at x=1106. Scan a row through the page.
    row = buffer.extract_dup((1920 * 500 + 731) * 4, 750 * 4)
    center = row[375 * 4 : 375 * 4 + 3]
    if identify(center) != 0:
        return None
    return sum(row[i : i + 3] == center for i in range(0, len(row), 4))


def thumbnails(buffer):
    # All eight fully visible thumbnails must belong to the same consecutive range.
    cells = [
        identify(buffer.extract_dup((1920 * y + x) * 4, 3))
        for y in (365, 515, 665, 815)
        for x in (526, 650)
    ]
    first = cells[0]
    if (
        first is not None
        and cells == list(range(first, first + 8))
        and page_color(buffer) == 0
    ):
        return first
    return None


class Monitor:
    def __init__(self, bus, call, remote, session):
        Gst.init(None)
        self.reset()
        screen = "org.gnome.Mutter.ScreenCast"
        session_id = call(
            remote,
            session,
            "org.freedesktop.DBus.Properties",
            "Get",
            "(ss)",
            remote + ".Session",
            "SessionId",
        )[0]
        cast = call(
            screen,
            "/org/gnome/Mutter/ScreenCast",
            screen,
            "CreateSession",
            "(a{sv})",
            {"remote-desktop-session-id": GLib.Variant("s", session_id)},
        )[0]
        self.stream = call(
            screen, cast, screen + ".Session", "RecordMonitor", "(sa{sv})", "", {}
        )[0]
        nodes = []

        def stream_added(bus, sender, path, interface, signal, params):
            nodes.append(params.unpack()[0])

        subscription = bus.signal_subscribe(
            screen,
            screen + ".Stream",
            "PipeWireStreamAdded",
            self.stream,
            None,
            0,
            stream_added,
        )
        call(remote, session, remote + ".Session", "Start")
        deadline = time.monotonic() + 5
        while not nodes:
            if time.monotonic() > deadline:
                raise RuntimeError("Mutter did not provide a PipeWire stream")
            GLib.MainContext.default().iteration(False)
            time.sleep(0.005)
        bus.signal_unsubscribe(subscription)
        self.pipeline = Gst.parse_launch(
            f"pipewiresrc path={nodes[0]} ! video/x-raw,format=BGRx,width=1920,height=1200 "
            "! appsink name=frames emit-signals=true sync=false"
        )
        self.pipeline.get_by_name("frames").connect("new-sample", self.capture)
        self.pipeline.set_state(Gst.State.PLAYING)

    def reset(self):
        self.samples = []
        self.probe = page_color

    def capture(self, sink):
        sample = sink.emit("pull-sample")
        received = time.monotonic_ns()
        self.samples.append((received, self.probe(sample.get_buffer())))
        return Gst.FlowReturn.OK

    def check(self):
        error = self.pipeline.get_bus().pop_filtered(Gst.MessageType.ERROR)
        if error:
            raise RuntimeError(error.parse_error())

    def wait_for(self, start, target, tolerance=0):
        deadline = start + 2_000_000_000
        while time.monotonic_ns() < deadline:
            for stamp, value in self.samples:
                if (
                    stamp >= start
                    and value is not None
                    and abs(value - target) <= tolerance
                ):
                    return value, (stamp - start) // 1000
            time.sleep(0.002)
        self.check()
        raise RuntimeError(f"Expected {target}, last samples: {self.samples[-5:]}")

    def page_times(self, pages, total, allow_skips):
        # Page colors repeat for each format. Count transitions, not video buffers.
        previous = 0
        observed = {}
        for stamp, index in self.samples:
            if index is None or index == previous:
                continue
            if pages == 1:
                # A unique color identifies each single-page book.
                position = index
                expected = previous + 1
                valid = index > previous if allow_skips else index == expected
            else:
                position = len(observed) + 1
                valid = index == position % pages
            if not valid or position >= total:
                raise RuntimeError(f"Unexpected page color {index} after {previous}")
            observed[position] = stamp
            previous = index
        if total - 1 not in observed:
            raise RuntimeError(f"Missing monitor samples: {list(observed)}")
        return observed

    def close(self):
        self.pipeline.set_state(Gst.State.NULL)
