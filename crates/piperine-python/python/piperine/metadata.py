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
    """One declared param: its path, type, exact value, ``where`` text, structural flag, origin and ``gradient``: ``yes``,
    or why it has none (``selects``, ``discrete only``, ``structural``, ``initial value``, ``not f64``, ``excluded``, ``foreign``)."""

    path: str
    name: str
    value_type: str
    value: object
    check: str | None
    structural: bool
    origin: str
    default: str | None
    docs: tuple[str, ...]
    settable: bool
    gradient: str

    @classmethod
    def _from_native(cls, native: _piperine._ParamInfo) -> ParamInfo:
        """Wrap the native mirror of one param."""
        return cls(native.path, native.name, native.value_type, native.value, native.check, native.structural, native.origin, native.default, tuple(native.docs), native.settable, native.gradient)


@dataclass(frozen=True)
class PortInfo:
    """One port of the top: its name, `in`/`out`/`inout` direction and type or nature."""

    name: str
    direction: str
    value_type: str
    docs: tuple[str, ...]

    @classmethod
    def _from_native(cls, native: _piperine._PortInfo) -> PortInfo:
        """Wrap the native mirror of one port."""
        return cls(native.name, native.direction, native.value_type, tuple(native.docs))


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
    docs: tuple[str, ...]

    @classmethod
    def _from_native(cls, native: _piperine._AliasInfo) -> AliasInfo:
        """Wrap the native mirror of one alias."""
        return cls(native.path, native.target, tuple(native.bindings), tuple(native.instances), tuple(native.docs))


@dataclass(frozen=True)
class ItemInfo:
    """One ``pub`` item: its path, `node`/`carrier`/`let`/`instance`, and its nature, type or module."""

    path: str
    kind: str
    value_type: str | None
    docs: tuple[str, ...]

    @classmethod
    def _from_native(cls, native: _piperine._ItemInfo) -> ItemInfo:
        """Wrap the native mirror of one item."""
        return cls(native.path, native.kind, native.value_type, tuple(native.docs))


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
    """One operating-point variable a ``print`` reads: the path it is named by, its type as written and its doc comments."""

    path: str
    value_type: str
    docs: tuple[str, ...]


@dataclass(frozen=True)
class InstanceInfo:
    """One instance: its path, the module placed and the doc comments of the ``let`` that places it."""

    path: str
    module: str
    docs: tuple[str, ...]


@dataclass(frozen=True)
class NodeInfo:
    """One analog node: its path, its nature and its doc comments."""

    path: str
    nature: str
    docs: tuple[str, ...]


@dataclass(frozen=True)
class CarrierInfo:
    """One discrete carrier: its path, its type as written and its doc comments."""

    path: str
    value_type: str
    docs: tuple[str, ...]


@dataclass(frozen=True)
class BranchInfo:
    """One branch: the instance that opens it, the paths of its nodes and `flow`, `potential` or `switch`."""

    instance: str
    plus: str
    minus: str
    kind: str


@dataclass(frozen=True)
class DriveInfo:
    """One definition of a carrier: the path of the carrier and the doc comments of the definition."""

    path: str
    docs: tuple[str, ...]


@dataclass(frozen=True)
class DocumentationInfo:
    """One documented declaration: its kind, qualified name, file, line and doc comments."""

    kind: str
    name: str
    file: str
    line: int
    docs: tuple[str, ...]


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
    instances: tuple[InstanceInfo, ...]
    nodes: tuple[NodeInfo, ...]
    carriers: tuple[CarrierInfo, ...]
    branches: tuple[BranchInfo, ...]
    drives: tuple[DriveInfo, ...]
    documentation: tuple[DocumentationInfo, ...]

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
            tuple(OperatingPointVariableInfo(path, value_type, tuple(docs)) for path, value_type, docs in native.operating_point_variables),
            tuple(InstanceInfo(path, module, tuple(docs)) for path, module, docs in native.instances),
            tuple(NodeInfo(path, nature, tuple(docs)) for path, nature, docs in native.nodes),
            tuple(CarrierInfo(path, value_type, tuple(docs)) for path, value_type, docs in native.carriers),
            tuple(BranchInfo(instance, plus, minus, kind) for instance, plus, minus, kind in native.branches),
            tuple(DriveInfo(path, tuple(docs)) for path, docs in native.drives),
            tuple(DocumentationInfo(kind, name, file, line, tuple(docs)) for kind, name, file, line, docs in native.documentation),
        )


__all__ = ["AliasInfo", "BranchInfo", "CarrierInfo", "DocumentationInfo", "DriveInfo", "InstanceInfo", "ItemInfo", "Metadata", "NodeInfo", "OperatingPointVariableInfo", "ParamInfo", "PortInfo", "SiteInfo", "StreamInfo"]
