"""What a session's design declares: params, top ports, record streams, aliases, ``pub`` items and ``emit`` sites.

The values are the Rust host's ``Metadata``: every param keeps its full path, type, exact value,
``where`` text, structural flag and origin (``default``, ``alias <path>``, ``placement``, ``host``); the
top's ports and every stream keep their declaration order, and every alias lists its instances. An analysis is not run to read them.
"""

from __future__ import annotations

from dataclasses import dataclass

from . import _piperine


@dataclass(frozen=True)
class ParamInfo:
    """One declared param: its path, type, exact value, ``where`` text, structural flag, origin and ``gradient``: ``available``,
    or why it has none (``selects``, ``discrete only``, ``structural``, ``not f64``, ``excluded``, ``foreign``)."""

    path: str
    name: str
    value_type: str
    value: object
    check: str | None
    structural: bool
    origin: str
    gradient: str

    @classmethod
    def _from_native(cls, native: _piperine._ParamInfo) -> ParamInfo:
        """Wrap the native mirror of one param."""
        return cls(native.path, native.name, native.value_type, native.value, native.check, native.structural, native.origin, native.gradient)


@dataclass(frozen=True)
class PortInfo:
    """One port of the top: its name, `in`/`out`/`inout` direction and type or nature."""

    name: str
    direction: str
    value_type: str

    @classmethod
    def _from_native(cls, native: _piperine._PortInfo) -> PortInfo:
        """Wrap the native mirror of one port."""
        return cls(native.name, native.direction, native.value_type)


@dataclass(frozen=True)
class StreamInfo:
    """One record stream: its full pin path and its value fields with their types."""

    path: str
    fields: tuple[tuple[str, str], ...]

    @classmethod
    def _from_native(cls, native: _piperine._StreamInfo) -> StreamInfo:
        """Wrap the native mirror of one stream."""
        return cls(native.path, tuple(native.fields))


@dataclass(frozen=True)
class AliasInfo:
    """One alias of the design: its path, target and bindings as written, and the instances placed through it."""

    path: str
    target: str
    bindings: tuple[tuple[str, str], ...]
    instances: tuple[str, ...]

    @classmethod
    def _from_native(cls, native: _piperine._AliasInfo) -> AliasInfo:
        """Wrap the native mirror of one alias."""
        return cls(native.path, native.target, tuple(native.bindings), tuple(native.instances))


@dataclass(frozen=True)
class ItemInfo:
    """One ``pub`` item: its path, `node`/`carrier`/`let`/`instance`, and its nature, type or module."""

    path: str
    kind: str
    value_type: str | None

    @classmethod
    def _from_native(cls, native: _piperine._ItemInfo) -> ItemInfo:
        """Wrap the native mirror of one item."""
        return cls(native.path, native.kind, native.value_type)


@dataclass(frozen=True)
class SiteInfo:
    """One ``emit`` site: the pin path of the stream it writes and the fields it gives with their types."""

    stream: str
    fields: tuple[tuple[str, str], ...]

    @classmethod
    def _from_native(cls, native: _piperine._SiteInfo) -> SiteInfo:
        """Wrap the native mirror of one site."""
        return cls(native.stream, tuple(native.fields))


@dataclass(frozen=True)
class OperatingPointVariableInfo:
    """One operating-point variable a ``print`` reads: the path it is named by and its type as written."""

    path: str
    value_type: str


@dataclass(frozen=True)
class Metadata:
    """The current Rust ``Metadata`` of a session."""

    params: tuple[ParamInfo, ...]
    ports: tuple[PortInfo, ...]
    streams: tuple[StreamInfo, ...]
    aliases: tuple[AliasInfo, ...]
    items: tuple[ItemInfo, ...]
    sites: tuple[SiteInfo, ...]
    operating_point_variables: tuple[OperatingPointVariableInfo, ...]

    @classmethod
    def _from_native(cls, native: _piperine._Metadata) -> Metadata:
        """Wrap the native mirror of a session's metadata."""
        return cls(
            tuple(ParamInfo._from_native(param) for param in native.params),
            tuple(PortInfo._from_native(port) for port in native.ports),
            tuple(StreamInfo._from_native(stream) for stream in native.streams),
            tuple(AliasInfo._from_native(alias) for alias in native.aliases),
            tuple(ItemInfo._from_native(item) for item in native.items),
            tuple(SiteInfo._from_native(site) for site in native.sites),
            tuple(OperatingPointVariableInfo(path, value_type) for path, value_type in native.operating_point_variables),
        )


__all__ = ["AliasInfo", "ItemInfo", "Metadata", "OperatingPointVariableInfo", "ParamInfo", "PortInfo", "SiteInfo", "StreamInfo"]
