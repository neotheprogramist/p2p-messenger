#!/usr/bin/env python3
"""Analyze P2P network logs and generate GIF animations of network topology."""

import io
import math
import re
from dataclasses import dataclass, field
from datetime import datetime, timedelta
from pathlib import Path
from typing import NamedTuple

import matplotlib.pyplot as plt
import networkx as nx
from PIL import Image

ANSI_ESCAPE = re.compile(r"\x1b\[[0-9;]*m")

PATTERNS: dict[str, re.Pattern[str]] = {
    "peer_started": re.compile(r"(\d{4}-\d{2}-\d{2}T[\d:.]+Z).*peer started.*peer_id=([\w]+)"),
    "connected_peers": re.compile(r"(\d{4}-\d{2}-\d{2}T[\d:.]+Z).*local_peer_id=([\w]+).*connected_peers\s*=\s*\[(.*?)\]"),
    "connection_established": re.compile(r"(\d{4}-\d{2}-\d{2}T[\d:.]+Z).*connection established.*local=([\w]+).*remote=([\w]+).*role=(dialer|listener)"),
    "connection_closed": re.compile(r"(\d{4}-\d{2}-\d{2}T[\d:.]+Z).*connection closed.*local=([\w]+).*remote=([\w]+)"),
}


class Edge(NamedTuple):
    dialer: str
    listener: str


@dataclass
class Event:
    timestamp: datetime
    event_type: str
    source: str
    source_file: str
    target: str = ""
    is_dialer: bool = False


@dataclass
class State:
    timestamp: datetime
    nodes: set[str] = field(default_factory=set)
    edges: set[Edge] = field(default_factory=set)
    description: str = ""

    def copy(self) -> "State":
        return State(self.timestamp, self.nodes.copy(), self.edges.copy(), self.description)


def parse_timestamp(ts: str) -> datetime:
    return datetime.fromisoformat(ts.replace("Z", "+00:00"))


def short_id(peer_id: str) -> str:
    return peer_id[:8] if len(peer_id) > 8 else peer_id


def parse_log_file(log_path: Path) -> list[Event]:
    content = ANSI_ESCAPE.sub("", log_path.read_text())
    source_file = log_path.stem
    events: list[Event] = []

    for line in content.splitlines():
        if m := PATTERNS["connected_peers"].search(line):
            events.append(Event(parse_timestamp(m[1]), "connected_peers", m[2], source_file))
        elif m := PATTERNS["peer_started"].search(line):
            events.append(Event(parse_timestamp(m[1]), "peer_started", m[2], source_file))
        elif m := PATTERNS["connection_established"].search(line):
            events.append(Event(parse_timestamp(m[1]), "connection_established", m[2], source_file, m[3], m[4] == "dialer"))
        elif m := PATTERNS["connection_closed"].search(line):
            events.append(Event(parse_timestamp(m[1]), "connection_closed", m[2], source_file, m[3]))

    return events


def collect_events(logs_dir: Path) -> list[Event]:
    events = [e for f in logs_dir.glob("*.log") for e in parse_log_file(f)]
    events.sort(key=lambda e: e.timestamp)
    return events


def build_peer_mapping(events: list[Event]) -> dict[str, str]:
    return {e.source: e.source_file for e in events if e.source.startswith("12D3") and e.source}


def create_states(events: list[Event], mapping: dict[str, str], window_ms: int = 100) -> list[State]:
    def name(peer_id: str) -> str:
        return mapping.get(peer_id, short_id(peer_id))

    states: list[State] = [State(events[0].timestamp - timedelta(milliseconds=1), description="Network starting...")]
    current = State(events[0].timestamp)
    seen_edges: set[Edge] = set()
    last_time: datetime | None = None

    for e in events:
        if last_time and (e.timestamp - last_time) > timedelta(milliseconds=window_ms) and current.nodes:
            states.append(current.copy())

        match e.event_type:
            case "peer_started":
                n = name(e.source)
                if n not in current.nodes:
                    current.nodes.add(n)
                    current.timestamp, current.description, last_time = e.timestamp, f"{n} started", e.timestamp

            case "connection_established":
                src, tgt = name(e.source), name(e.target)
                current.nodes |= {src, tgt}
                edge = Edge(src, tgt) if e.is_dialer else Edge(tgt, src)
                if edge not in seen_edges:
                    seen_edges.add(edge)
                    current.edges.add(edge)
                    current.timestamp, current.description, last_time = e.timestamp, f"{edge.dialer} → {edge.listener}", e.timestamp

            case "connection_closed":
                src, tgt = name(e.source), name(e.target)
                for edge in [Edge(src, tgt), Edge(tgt, src)]:
                    if edge in current.edges:
                        current.edges.discard(edge)
                        seen_edges.discard(edge)
                        current.timestamp, current.description, last_time = e.timestamp, f"{edge.dialer} ✗ {edge.listener}", e.timestamp
                        break

    if current.nodes:
        states.append(current.copy())
    return states


def get_positions(nodes: list[str]) -> dict[str, tuple[float, float]]:
    peers = sorted(n for n in nodes if n != "bootstrap")
    positions: dict[str, tuple[float, float]] = {"bootstrap": (0.0, 0.0)} if "bootstrap" in nodes else {}
    for i, node in enumerate(peers):
        angle = 2 * math.pi * i / len(peers) - math.pi / 2 if peers else 0
        positions[node] = (1.5 * math.cos(angle), 1.5 * math.sin(angle))
    return positions


def render_frame(state: State, positions: dict[str, tuple[float, float]], frame: int, total: int, title: str) -> Image.Image:
    fig, ax = plt.subplots(figsize=(10, 10), facecolor="#1a1a2e")
    ax.set_facecolor("#1a1a2e")

    G = nx.DiGraph()
    G.add_nodes_from(state.nodes)
    G.add_edges_from((e.dialer, e.listener) for e in state.edges)

    if G.nodes():
        pos = {n: positions.get(n, (0, 0)) for n in G.nodes()}
        colors = ["#ff6b6b" if n == "bootstrap" else "#4ecdc4" for n in G.nodes()]
        sizes = [1500 if n == "bootstrap" else 1000 for n in G.nodes()]

        nx.draw_networkx_edges(G, pos, ax=ax, alpha=1, width=2.5, edge_color="#64dfdf", arrows=True, arrowstyle="->", arrowsize=20, node_size=sizes, min_source_margin=20, min_target_margin=20)
        nx.draw_networkx_nodes(G, pos, ax=ax, node_color=colors, node_size=sizes, alpha=0.95, edgecolors="#fff", linewidths=2)
        nx.draw_networkx_labels(G, pos, ax=ax, font_size=9, font_weight="bold", font_color="#fff")

    ax.set_title(title, fontsize=16, fontweight="bold", color="#fff", pad=20)
    ax.text(0.5, 1.02, state.timestamp.strftime("%H:%M:%S.%f")[:-3], transform=ax.transAxes, ha="center", va="bottom", fontsize=12, color="#a0a0a0", family="monospace")
    if state.description:
        ax.text(0.5, -0.05, state.description, transform=ax.transAxes, ha="center", va="top", fontsize=11, color="#64dfdf", style="italic")
    ax.text(0.5, -0.08, f"Nodes: {len(G.nodes())}  |  Connections: {len(G.edges())}  |  Frame: {frame}/{total}", transform=ax.transAxes, ha="center", va="top", fontsize=9, color="#808080")

    ax.axis("off")
    ax.set_aspect("equal")
    ax.set_xlim(-2.5, 2.5)
    ax.set_ylim(-2.5, 2.5)

    buf = io.BytesIO()
    fig.savefig(buf, format="png", bbox_inches="tight", dpi=100, facecolor="#1a1a2e")
    buf.seek(0)
    img = Image.open(buf).convert("RGB")
    plt.close(fig)
    return img


def create_gif(states: list[State], output: Path, title: str = "P2P Network Topology") -> None:
    if not states:
        print("No states to render")
        return

    all_nodes = {n for s in states for n in s.nodes}
    positions = get_positions(list(all_nodes))
    print(f"Fixed positions for {len(all_nodes)} nodes")

    print(f"Rendering {len(states)} frames...")
    images = [render_frame(s, positions, i + 1, len(states), title) for i, s in enumerate(states)]
    for i in range(0, len(images), 10):
        print(f"  Rendered {min(i + 10, len(images))}/{len(images)} frames")

    durations = [800] + [400] * max(0, len(images) - 2) + [1500] if len(images) > 2 else [1000] * len(images)
    images[0].save(output, save_all=True, append_images=images[1:], duration=durations, loop=0)
    print(f"Done! GIF saved to {output} ({len(images)} frames, {sum(durations) / 1000:.1f}s)")


def filter_for_peer(states: list[State], peer: str) -> list[State]:
    filtered: list[State] = []
    last_edges: set[Edge] | None = None

    for s in states:
        if peer not in s.nodes:
            continue
        peer_edges = {e for e in s.edges if peer in (e.dialer, e.listener)}
        if last_edges is None or peer_edges != last_edges:
            connected = {peer} | {e.dialer for e in peer_edges} | {e.listener for e in peer_edges}
            desc = s.description if peer in s.description else f"{peer}: {len(peer_edges)} connections"
            filtered.append(State(s.timestamp, connected, peer_edges.copy(), desc))
            last_edges = peer_edges.copy()

    return filtered


def main() -> None:
    logs_dir = Path(__file__).parent.parent / "logs"

    if not logs_dir.exists():
        print(f"Error: Logs directory not found: {logs_dir}\nRun containers first and dump logs to logs/")
        return

    if not (log_files := list(logs_dir.glob("*.log"))):
        print(f"Error: No log files found in {logs_dir}")
        return

    print(f"Found {len(log_files)} log files")
    events = collect_events(logs_dir)
    print(f"  Found {len(events)} events")

    if not events:
        print("No events found")
        return

    mapping = build_peer_mapping(events)
    print(f"  Identified {len(mapping)} peers:")
    for pid, name in sorted(mapping.items(), key=lambda x: x[1]):
        print(f"    {name}: {short_id(pid)}...")

    states = create_states(events, mapping, window_ms=50)
    print(f"  Created {len(states)} states")

    if not states:
        print("No topology states created")
        return

    print("\n=== Combined Network Topology ===")
    create_gif(states, logs_dir / "network_topology.gif", "P2P Network Topology (All Peers)")

    peers = sorted(mapping.values())
    print(f"\n=== Generating {len(peers)} peer GIFs ===")
    for peer in peers:
        print(f"\n--- {peer} ---")
        if peer_states := filter_for_peer(states, peer):
            print(f"  Found {len(peer_states)} states")
            create_gif(peer_states, logs_dir / f"topology_{peer}.gif", f"{peer.capitalize()} View")
        else:
            print(f"  No states for {peer}")

    print(f"\n=== GIFs generated in {logs_dir} ===")
    for gif in sorted(logs_dir.glob("*.gif")):
        print(f"  - {gif.name}")


if __name__ == "__main__":
    main()
