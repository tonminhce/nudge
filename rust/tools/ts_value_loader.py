"""Minimal TypeScript value loader used by the standard-application generator.

It reads the upstream Twenty 2.61.0 sources and evaluates the exported
object literals into plain Python data. Only the expression subset used by the
standard-application content files is supported.
"""

import os
import re
import uuid

SHARED_SRC = "packages/twenty-shared/src"
SERVER_SRC = "packages/twenty-server/src"

TOKEN_RE = re.compile(
    r"""
    (?P<ws>\s+)
  | (?P<comment>//[^\n]*|/\*.*?\*/)
  | (?P<string>'(?:[^'\\]|\\.)*'|"(?:[^"\\]|\\.)*"|`(?:[^`\\$]|\\.)*`)
  | (?P<number>\d+\.\d+|\d+)
  | (?P<spread>\.\.\.)
  | (?P<ident>[A-Za-z_$][A-Za-z0-9_$]*)
  | (?P<punct>[{}()\[\],:;.=?!<>&|+\-*/%])
    """,
    re.X | re.S,
)


class ParseError(Exception):
    pass


class Imported:
    """A lazily resolved re-export of another upstream module."""

    def __init__(self, path, name):
        self.path = path
        self.name = name


class Tokenizer:
    def __init__(self, text):
        self.tokens = []
        position = 0
        while position < len(text):
            match = TOKEN_RE.match(text, position)
            if match is None:
                raise ParseError("unexpected character %r" % text[position])
            position = match.end()
            kind = match.lastgroup
            if kind in ("ws", "comment"):
                continue
            self.tokens.append((kind, match.group()))
        self.index = 0

    def peek(self):
        if self.index >= len(self.tokens):
            return None
        return self.tokens[self.index]

    def next(self):
        token = self.peek()
        if token is None:
            raise ParseError("unexpected end of input")
        self.index += 1
        return token

    def expect(self, value):
        token = self.next()
        if token[1] != value:
            raise ParseError("expected %r got %r" % (value, token[1]))
        return token


def parse_string(raw):
    quote = raw[0]
    body = raw[1:-1]
    if quote == "`":
        return body
    body = body.replace("\\'", "'").replace('\\"', '"')
    body = body.replace("\\\\", "\\")
    body = body.replace("\\n", "\n").replace("\\t", "\t")
    return body


class Parser:
    def __init__(self, text):
        self.tokenizer = Tokenizer(text)

    def parse_expression(self):
        return self.parse_ternary()

    def parse_ternary(self):
        condition = self.parse_binary()
        token = self.tokenizer.peek()
        if token and token[1] == "?":
            self.tokenizer.next()
            consequent = self.parse_ternary()
            self.tokenizer.expect(":")
            alternate = self.parse_ternary()
            return ("ternary", condition, consequent, alternate)
        return condition

    def parse_binary(self):
        left = self.parse_unary()
        while True:
            token = self.tokenizer.peek()
            if not token or token[0] != "punct":
                return left
            operator = token[1]
            if operator in ("=>", "?", ":", ",", ";", ")", "]", "}", "="):
                return left
            self.tokenizer.next()
            right = self.parse_unary()
            left = ("binary", operator, left, right)

    def parse_unary(self):
        token = self.tokenizer.peek()
        if token and token[0] == "punct" and token[1] in ("!", "-", "+"):
            self.tokenizer.next()
            return ("unary", token[1], self.parse_unary())
        return self.parse_postfix()

    def parse_postfix(self):
        value = self.parse_primary()
        while True:
            token = self.tokenizer.peek()
            if not token:
                return value
            if token[1] == ".":
                self.tokenizer.next()
                name = self.tokenizer.next()
                if name[0] != "ident":
                    raise ParseError("expected identifier after '.'")
                value = ("member", value, name[1])
                continue
            if token[1] == "[":
                self.tokenizer.next()
                key = self.parse_expression()
                self.tokenizer.expect("]")
                value = ("member", value, ("computed", key))
                continue
            if token[1] == "(":
                self.tokenizer.next()
                arguments = []
                if not (self.tokenizer.peek() and self.tokenizer.peek()[1] == ")"):
                    while True:
                        arguments.append(self.parse_expression())
                        nxt = self.tokenizer.next()
                        if nxt[1] == ")":
                            break
                        if nxt[1] != ",":
                            raise ParseError("expected ',' or ')' in arguments")
                        if self.tokenizer.peek() and self.tokenizer.peek()[1] == ")":
                            self.tokenizer.next()
                            break
                value = ("call", value, arguments)
                continue
            return value

    def parse_primary(self):
        token = self.tokenizer.next()
        kind, raw = token
        if kind == "string":
            return ("string", parse_string(raw))
        if kind == "number":
            return ("number", float(raw))
        if kind == "spread":
            return ("spread", self.parse_unary())
        if kind == "ident":
            if raw == "true":
                return ("boolean", True)
            if raw == "false":
                return ("boolean", False)
            if raw == "null":
                return ("null", None)
            if raw == "undefined":
                return ("undefined", None)
            return ("ident", raw)
        if raw == "{":
            return self.parse_object()
        if raw == "[":
            return self.parse_array()
        if raw == "(":
            inner = self.parse_expression()
            self.tokenizer.expect(")")
            return inner
        raise ParseError("unexpected token %r" % raw)

    def parse_object(self):
        pairs = []
        while True:
            token = self.tokenizer.peek()
            if token and token[1] == "}":
                self.tokenizer.next()
                break
            key_token = self.tokenizer.next()
            if key_token[0] == "spread":
                pairs.append(("spread", self.parse_postfix()))
            else:
                if key_token[0] == "string":
                    key = parse_string(key_token[1])
                elif key_token[0] == "number":
                    key = key_token[1]
                elif key_token[0] == "ident":
                    key = key_token[1]
                else:
                    raise ParseError("unexpected object key %r" % key_token[1])
                self.tokenizer.expect(":")
                pairs.append(("key", key, self.parse_expression()))
            nxt = self.tokenizer.next()
            if nxt[1] == ",":
                if self.tokenizer.peek() and self.tokenizer.peek()[1] == "}":
                    self.tokenizer.next()
                    break
                continue
            if nxt[1] == "}":
                break
            raise ParseError("expected ',' or '}' in object literal")
        return ("object", pairs)

    def parse_array(self):
        items = []
        while True:
            token = self.tokenizer.peek()
            if token and token[1] == "]":
                self.tokenizer.next()
                break
            items.append(self.parse_expression())
            nxt = self.tokenizer.next()
            if nxt[1] == ",":
                if self.tokenizer.peek() and self.tokenizer.peek()[1] == "]":
                    self.tokenizer.next()
                    break
                continue
            if nxt[1] == "]":
                break
            raise ParseError("expected ',' or ']' in array literal")
        return ("array", items)


IMPORT_RE = re.compile(
    r"import\s+(?:type\s+)?(?P<names>[^;]*?)\s+from\s+'(?P<path>[^']+)';",
    re.S,
)
REEXPORT_RE = re.compile(
    r"export\s+(?:type\s+)?\{(?P<names>[^}]*)\}\s*from\s*'(?P<path>[^']+)';",
    re.S,
)
STAR_EXPORT_RE = re.compile(r"export\s+\*\s+from\s*'(?P<path>[^']+)';")
EXPORT_LIST_RE = re.compile(r"export\s+\{(?P<names>[^{}]*)\};", re.S)
NAMED_RE = re.compile(r"\{(?P<names>[^}]*)\}")


def split_specifier_list(raw):
    entries = []
    for entry in raw.split(","):
        entry = entry.strip().replace("type ", "").strip()
        if not entry:
            continue
        if " as " in entry:
            source, alias = [part.strip() for part in entry.split(" as ")]
        else:
            source = alias = entry
        entries.append((source, alias))
    return entries


def skip_balanced(text, position, opening, closing):
    depth = 0
    while position < len(text):
        char = text[position]
        if char == opening:
            depth += 1
        elif char == closing:
            depth -= 1
            if depth == 0:
                return position + 1
        elif char in "\"'`":
            quote = char
            position += 1
            while position < len(text) and text[position] != quote:
                position += 2 if text[position] == "\\" else 1
        position += 1
    return position


def is_arrow_declaration(text, position):
    while position < len(text) and text[position] in " \t\r\n":
        position += 1
    if text.startswith("async", position):
        position += len("async")
        while position < len(text) and text[position] in " \t\r\n":
            position += 1
    if position < len(text) and text[position] == "(":
        position = skip_balanced(text, position, "(", ")")
        while position < len(text) and text[position] in " \t\r\n":
            position += 1
        if position < len(text) and text[position] == ":":
            depth = 0
            while position < len(text):
                if text[position] in "([{":
                    depth += 1
                elif text[position] in ")]}":
                    if depth == 0:
                        break
                    depth -= 1
                elif depth == 0 and text.startswith("=>", position):
                    break
                elif depth == 0 and text[position] == ";":
                    break
                position += 1
    return text.startswith("=>", position)


class Repository:
    def __init__(self, root):
        self.root = root
        self.modules = {}
        self.module_scopes = {}
        self.loading = set()
        self.natives = {}
        self._install_natives()

    def resolve_path(self, specifier, importer):
        candidates = []
        if specifier.startswith("@/"):
            candidates.append(os.path.join(SHARED_SRC, specifier[2:]))
            candidates.append(os.path.join(SERVER_SRC, specifier[2:]))
        elif specifier.startswith("src/"):
            candidates.append(os.path.join(SERVER_SRC, specifier[4:]))
        elif specifier.startswith("twenty-shared/"):
            candidates.append(os.path.join(SHARED_SRC, specifier[len("twenty-shared/") :]))
        elif specifier.startswith("."):
            candidates.append(
                os.path.normpath(os.path.join(os.path.dirname(importer), specifier))
            )
        else:
            return None
        for candidate in candidates:
            for path in (
                candidate + ".ts",
                os.path.join(candidate, "index.ts"),
                candidate,
            ):
                if os.path.isfile(os.path.join(self.root, path)):
                    return path
        return None

    def _resolve_named(self, specifier, target, name):
        if specifier == "twenty-shared/types":
            for candidate in (
                os.path.join(SHARED_SRC, "types", name + ".ts"),
                os.path.join(SHARED_SRC, "types", "page-layout", name + ".ts"),
            ):
                if os.path.isfile(os.path.join(self.root, candidate)):
                    return Imported(candidate, name)
        return Imported(target, name)

    def optional_load(self, path):
        pending_before = set(self.loading)
        try:
            return self.load_module(path)
        except ParseError:
            for added in self.loading - pending_before:
                self.loading.discard(added)
            return None

    def load_module(self, path):
        if path in self.modules:
            return self.modules[path]
        if path in self.loading:
            return {}
        self.loading.add(path)
        full = os.path.join(self.root, path)
        with open(full) as handle:
            text = handle.read()

        scope = dict(self.natives)

        for match in IMPORT_RE.finditer(text):
            specifier = match.group("path")
            names = match.group("names")
            target = self.resolve_path(specifier, path)
            if target is None:
                continue
            named = NAMED_RE.search(names)
            if named:
                for entry in named.group("names").split(","):
                    entry = entry.strip()
                    if not entry:
                        continue
                    entry = entry.replace("type ", "").strip()
                    if " as " in entry:
                        source, alias = [part.strip() for part in entry.split(" as ")]
                    else:
                        source = alias = entry
                    resolved = self._resolve_named(specifier, target, source)
                    if resolved is not None:
                        scope[alias] = resolved
            else:
                default = names.strip()
                if default and default not in ("*", "type"):
                    scope[default] = Imported(target, "default")

        text = IMPORT_RE.sub("", text)
        text = re.sub(r"export\s+type\s+[^;]+;", "", text)
        text = re.sub(r"export\s+interface\s+\w+\s*\{[^}]*\}", "", text)
        text = re.sub(r"export\s+declare\s+[^;]+;", "", text)

        exported_names = []

        for match in REEXPORT_RE.finditer(text):
            target = self.resolve_path(match.group("path"), path)
            if target is None:
                continue
            for source, alias in split_specifier_list(match.group("names")):
                scope[alias] = Imported(target, source)
                exported_names.append(alias)
        text = REEXPORT_RE.sub("", text)

        star_paths = []
        for match in STAR_EXPORT_RE.finditer(text):
            target = self.resolve_path(match.group("path"), path)
            if target is not None:
                star_paths.append(target)
        text = STAR_EXPORT_RE.sub("", text)

        for match in re.finditer(
            r"export\s+enum\s+([A-Za-z_$][\w$]*)\s*\{", text
        ):
            scope[match.group(1)] = self._parse_enum(text, match.end() - 1)
            exported_names.append(match.group(1))

        for match in re.finditer(
            r"export\s+const\s+([A-Za-z_$][\w$]*)\s*(?::[^=;]+)?=", text
        ):
            name = match.group(1)
            if is_arrow_declaration(text, match.end()):
                continue
            try:
                value = self._parse_value(text, match.end(), scope)
            except ParseError as error:
                if "=>" not in text[match.end() : match.end() + 600]:
                    raise ParseError(
                        "%s: %s while parsing %s at %d"
                        % (path, error, name, match.end())
                    ) from error
                continue
            scope[name] = value
            exported_names.append(name)

        for match in re.finditer(
            r"(?m)^(?<!export )(?<!\.)\bconst\s+([A-Za-z_$][\w$]*)\s*(?::[^=;]+)?=", text
        ):
            name = match.group(1)
            if name in scope:
                continue
            try:
                scope[name] = self._parse_value(text, match.end(), scope)
            except ParseError as error:
                if "=>" in text[match.end() : match.end() + 600]:
                    continue
                raise ParseError(
                    "%s: %s while parsing local %s at %d" % (path, error, name, match.end())
                ) from error

        for match in EXPORT_LIST_RE.finditer(text):
            for source, alias in split_specifier_list(match.group("names")):
                if source not in scope:
                    raise ParseError("%s: cannot re-export unknown %s" % (path, source))
                if alias not in exported_names:
                    exported_names.append(alias)
                    scope[alias] = scope[source]

        def resolve_entry(name):
            value = scope[name]
            if isinstance(value, Imported):
                target = self.optional_load(value.path)
                if target is None:
                    return value
                if name in target:
                    return target[value.name]
                return scope[value.name] if value.name in scope else None
            return value

        exported = {name: resolve_entry(name) for name in exported_names}
        for star_path in star_paths:
            reexported = self.load_module(star_path)
            for name, value in reexported.items():
                scope.setdefault(name, value)
                if name not in exported:
                    exported[name] = value
        self.modules[path] = exported
        self.module_scopes[path] = scope
        self.loading.discard(path)
        return exported

    def extract_contexts(self, path):
        """Return every `context: { ... }` object literal of an upstream file."""
        if path not in self.module_scopes:
            self.load_module(path)
        scope = self.module_scopes[path]
        with open(os.path.join(self.root, path)) as handle:
            text = handle.read()
        contexts = []
        for match in re.finditer(r"\bcontext\s*:\s*\{", text):
            start = text.index("{", match.start())
            parser = Parser(text[start:])
            contexts.append(self.evaluate(parser.parse_expression(), scope))
        return contexts

    def extract_builder_calls(self, path, callee):
        """Return each object argument passed to `callee` inside an upstream file."""
        if path not in self.module_scopes:
            self.load_module(path)
        scope = dict(self.module_scopes[path])
        scope.setdefault("args", {})
        with open(os.path.join(self.root, path)) as handle:
            text = handle.read()
        calls = []
        for match in re.finditer(r"\b%s\s*(?:<[^>]*>)?\(\s*\{" % re.escape(callee), text):
            start = text.index("{", match.end() - 1)
            parser = Parser(text[start:])
            calls.append(self.evaluate(parser.parse_expression(), scope))
        return calls

    def _parse_enum(self, text, position):
        end = text.index("}", position)
        body = text[position + 1 : end]
        members = {}
        for line in body.split(","):
            line = line.strip()
            if not line or "=" not in line:
                continue
            key, raw = line.split("=", 1)
            raw = raw.strip()
            members[key.strip()] = parse_string(raw) if raw.startswith("'") else raw
        return members

    def _parse_value(self, text, position, scope):
        parser = Parser(text[position:])
        return self.evaluate(parser.parse_expression(), scope)

    def evaluate(self, node, scope):
        kind = node[0]
        if kind == "object":
            result = {}
            for pair in node[1]:
                if pair[0] == "spread":
                    value = self.evaluate(pair[1], scope)
                    if isinstance(value, dict):
                        result.update(value)
                    continue
                key = pair[1]
                value = self.evaluate(pair[2], scope)
                if isinstance(key, tuple) and key[0] == "computed":
                    key = self.evaluate(key[1], scope)
                result[key] = value
            return result
        if kind == "array":
            return [self.evaluate(item, scope) for item in node[1]]
        if kind == "string":
            return node[1]
        if kind == "number":
            return node[1]
        if kind == "boolean":
            return node[1]
        if kind in ("null", "undefined"):
            return None
        if kind == "spread":
            return self.evaluate(node[1], scope)
        if kind == "member":
            base = self.evaluate(node[1], scope)
            key = node[2]
            if isinstance(key, tuple):
                key = self.evaluate(key[1], scope)
            if isinstance(base, dict):
                return base.get(key)
            return None
        if kind == "call":
            return self.evaluate_call(node, scope)
        if kind == "ident":
            name = node[1]
            if name in scope:
                value = scope[name]
                if isinstance(value, Imported):
                    module = self.load_module(value.path)
                    if value.name not in module:
                        raise ParseError(
                            "%s does not export %s" % (value.path, value.name)
                        )
                    return module[value.name]
                return value
            raise ParseError("unknown identifier %s" % name)
        if kind == "ternary":
            test = self.evaluate(node[1], scope)
            return self.evaluate(node[2] if test else node[3], scope)
        if kind == "binary":
            operator = node[1]
            left = self.evaluate(node[2], scope)
            right = self.evaluate(node[3], scope)
            if operator == "||":
                return left if left else right
            if operator == "??":
                return right if left is None else left
            if operator == "&&":
                return left and right
            if operator == "===":
                return left == right
            return left
        if kind == "unary":
            value = self.evaluate(node[2], scope)
            if node[1] == "!":
                return not value
            if node[1] == "-":
                return -value
            return value
        raise ParseError("cannot evaluate %r" % (node,))

    def evaluate_call(self, node, scope):
        callee_node = node[1]
        arguments = [self.evaluate(argument, scope) for argument in node[2]]
        if callee_node[0] != "ident":
            raise ParseError("unsupported call target %r" % (callee_node,))
        name = callee_node[1]
        native = self.natives.get(name)
        if native is not None:
            return native(*arguments)
        raise ParseError("unknown function %s" % name)

    def _install_natives(self):
        application_uid = "20202020-64aa-4b6f-b003-9c74b97cee20"

        def deterministic_uuid(entity_namespace, value, application_universal_identifier):
            return str(
                uuid.uuid5(
                    uuid.UUID(application_universal_identifier),
                    "%s:%s" % (entity_namespace, value),
                )
            )

        self.natives["computeDeterministicUuid"] = lambda args: deterministic_uuid(
            args["entityNamespace"],
            args["value"],
            args["applicationUniversalIdentifier"],
        )
        self.natives["msg"] = lambda args: args["message"]
        self.natives["i18nLabel"] = lambda value: value
        self.natives[
            "TWENTY_STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER"
        ] = application_uid

        system_field_names = [
            "id",
            "createdAt",
            "updatedAt",
            "deletedAt",
            "createdBy",
            "updatedBy",
            "position",
            "searchVector",
        ]

        def build_standard_object_system_fields(object_universal_identifier):
            return {
                field_name: {
                    "universalIdentifier": deterministic_uuid(
                        "fieldMetadata",
                        "%s:%s" % (object_universal_identifier, field_name),
                        application_uid,
                    )
                }
                for field_name in system_field_names
            }

        def build_standard_object_base_fields(object_universal_identifier):
            fields = build_standard_object_system_fields(object_universal_identifier)
            return {
                name: fields[name]
                for name in ("id", "createdAt", "updatedAt", "deletedAt")
            }

        def build_standard_object_index_view(args):
            object_universal_identifier = args["objectUniversalIdentifier"]
            fields = args["fields"]
            view_field_names = args["viewFieldNames"]
            view_universal_identifier = deterministic_uuid(
                "view",
                "%s:INDEX" % object_universal_identifier,
                application_uid,
            )
            view_fields = {}
            for view_field_name in view_field_names:
                field = fields[view_field_name]
                view_fields[view_field_name] = {
                    "universalIdentifier": deterministic_uuid(
                        "viewField",
                        "%s:%s" % (view_universal_identifier, field["universalIdentifier"]),
                        application_uid,
                    )
                }
            return {
                "universalIdentifier": view_universal_identifier,
                "viewFields": view_fields,
            }

        def build_standard_object_record_page_fields_view(args):
            object_universal_identifier = args["objectUniversalIdentifier"]
            fields = args["fields"]
            view_field_names = args["viewFieldNames"]
            view_field_group_names = args["viewFieldGroupNames"]
            view_universal_identifier = deterministic_uuid(
                "view",
                "%s:FIELDS_WIDGET" % object_universal_identifier,
                application_uid,
            )
            view_fields = {}
            for view_field_name in view_field_names:
                field = fields[view_field_name]
                view_fields[view_field_name] = {
                    "universalIdentifier": deterministic_uuid(
                        "viewField",
                        "%s:%s" % (view_universal_identifier, field["universalIdentifier"]),
                        application_uid,
                    )
                }
            view_field_groups = {}
            for group_name, group_label in view_field_group_names.items():
                view_field_groups[group_name] = {
                    "universalIdentifier": deterministic_uuid(
                        "viewFieldGroup",
                        "%s:%s" % (view_universal_identifier, group_label),
                        application_uid,
                    )
                }
            return {
                "universalIdentifier": view_universal_identifier,
                "viewFields": view_fields,
                "viewFieldGroups": view_field_groups,
            }

        def build_standard_object_record_page_layout(args):
            page_layout_universal_identifier = deterministic_uuid(
                "pageLayout",
                "%s:RECORD_PAGE" % args["objectUniversalIdentifier"],
                application_uid,
            )
            tabs = {}
            for tab_key, tab_spec in args["tabs"].items():
                tab_universal_identifier = deterministic_uuid(
                    "pageLayoutTab",
                    "%s:%s" % (page_layout_universal_identifier, tab_spec["title"]),
                    application_uid,
                )
                widgets = {}
                for widget_key, widget_title in tab_spec["widgets"].items():
                    widgets[widget_key] = {
                        "universalIdentifier": deterministic_uuid(
                            "pageLayoutWidget",
                            "%s:%s" % (tab_universal_identifier, widget_title),
                            application_uid,
                        )
                    }
                tabs[tab_key] = {
                    "universalIdentifier": tab_universal_identifier,
                    "widgets": widgets,
                }
            return {
                "universalIdentifier": page_layout_universal_identifier,
                "tabs": tabs,
            }

        self.natives[
            "buildStandardObjectRecordPageLayout"
        ] = build_standard_object_record_page_layout
        self.natives["buildStandardObjectSystemFields"] = build_standard_object_system_fields
        self.natives["buildStandardObjectBaseFields"] = build_standard_object_base_fields
        self.natives["buildStandardObjectIndexView"] = build_standard_object_index_view
        self.natives[
            "buildStandardObjectRecordPageFieldsView"
        ] = build_standard_object_record_page_fields_view

        self.natives["getFieldUniversalIdentifier"] = lambda args: deterministic_uuid(
            "fieldMetadata",
            "%s:%s" % (args["objectUniversalIdentifier"], args["name"]),
            args["applicationUniversalIdentifier"],
        )
        self.natives[
            "getSystemRelationFieldUniversalIdentifier"
        ] = lambda args: deterministic_uuid(
            "fieldMetadata",
            "%s:systemRelation:%s"
            % (
                args["objectUniversalIdentifier"],
                args["relationTargetObjectUniversalIdentifier"],
            ),
            args["applicationUniversalIdentifier"],
        )
        self.natives["getSystemViewUniversalIdentifier"] = lambda args: deterministic_uuid(
            "view",
            "%s:%s" % (args["objectUniversalIdentifier"], args["viewKey"]),
            args["objectMetadataApplicationUniversalIdentifier"],
        )
        self.natives[
            "getSystemViewFieldUniversalIdentifier"
        ] = lambda args: deterministic_uuid(
            "viewField",
            "%s:%s"
            % (
                args["viewUniversalIdentifier"],
                args["fieldMetadataUniversalIdentifier"],
            ),
            args["fieldMetadataApplicationUniversalIdentifier"],
        )
        self.natives[
            "getSystemViewFieldGroupUniversalIdentifier"
        ] = lambda args: deterministic_uuid(
            "viewFieldGroup",
            "%s:%s" % (args["viewUniversalIdentifier"], args["name"]),
            args["objectMetadataApplicationUniversalIdentifier"],
        )
        self.natives["getPageLayoutUniversalIdentifier"] = lambda args: deterministic_uuid(
            "pageLayout",
            (
                "%s:%s" % (args["objectUniversalIdentifier"], args["name"])
                if args.get("objectUniversalIdentifier")
                else args["name"]
            ),
            args["applicationUniversalIdentifier"],
        )
        self.natives[
            "getSystemRecordPageLayoutUniversalIdentifier"
        ] = lambda args: deterministic_uuid(
            "pageLayout",
            "%s:RECORD_PAGE" % args["objectUniversalIdentifier"],
            args["objectMetadataApplicationUniversalIdentifier"],
        )
        self.natives[
            "getSystemRecordFormPageLayoutUniversalIdentifier"
        ] = lambda args: deterministic_uuid(
            "pageLayout",
            "%s:RECORD_FORM" % args["objectUniversalIdentifier"],
            args["objectMetadataApplicationUniversalIdentifier"],
        )
        self.natives[
            "getSystemPageLayoutTabUniversalIdentifier"
        ] = lambda args: deterministic_uuid(
            "pageLayoutTab",
            "%s:%s" % (args["pageLayoutUniversalIdentifier"], args["title"]),
            args["objectMetadataApplicationUniversalIdentifier"],
        )
        self.natives[
            "getSystemPageLayoutWidgetUniversalIdentifier"
        ] = lambda args: deterministic_uuid(
            "pageLayoutWidget",
            "%s:%s" % (args["pageLayoutTabUniversalIdentifier"], args["title"]),
            args["objectMetadataApplicationUniversalIdentifier"],
        )
        self.natives[
            "getSystemFormFieldPageLayoutWidgetUniversalIdentifier"
        ] = lambda args: deterministic_uuid(
            "pageLayoutWidget",
            "%s:%s"
            % (
                args["pageLayoutTabUniversalIdentifier"],
                args["fieldMetadataUniversalIdentifier"],
            ),
            args["fieldMetadataApplicationUniversalIdentifier"],
        )
        self.natives[
            "getFolderNavigationMenuItemUniversalIdentifier"
        ] = lambda args: deterministic_uuid(
            "navigationMenuItem",
            "FOLDER:%s" % args["name"],
            args["applicationUniversalIdentifier"],
        )
        self.natives[
            "getObjectNavigationMenuItemUniversalIdentifier"
        ] = lambda args: deterministic_uuid(
            "navigationMenuItem",
            "OBJECT:%s" % args["objectUniversalIdentifier"],
            args["applicationUniversalIdentifier"],
        )
        self.natives[
            "getViewNavigationMenuItemUniversalIdentifier"
        ] = lambda args: deterministic_uuid(
            "navigationMenuItem",
            "VIEW:%s" % args["viewUniversalIdentifier"],
            args["applicationUniversalIdentifier"],
        )
        self.natives[
            "getLinkNavigationMenuItemUniversalIdentifier"
        ] = lambda args: deterministic_uuid(
            "navigationMenuItem",
            "LINK:%s" % args["link"],
            args["applicationUniversalIdentifier"],
        )
        self.natives[
            "getSystemNavigationCommandMenuItemUniversalIdentifier"
        ] = lambda args: deterministic_uuid(
            "commandMenuItem",
            "%s:navigation" % args["objectUniversalIdentifier"],
            args["objectMetadataApplicationUniversalIdentifier"],
        )
        self.natives[
            "getWorkflowCommandMenuItemUniversalIdentifier"
        ] = lambda args: deterministic_uuid(
            "commandMenuItem",
            "%s:workflow" % args["workflowUniversalIdentifier"],
            args["applicationUniversalIdentifier"],
        )
        self.natives[
            "getApplicationGrantRoleUniversalIdentifier"
        ] = lambda args: deterministic_uuid(
            "role",
            "%s:APPLICATION_GRANT" % args["grantedApplicationUniversalIdentifier"],
            args["workspaceCustomApplicationUniversalIdentifier"],
        )
        self.natives["getRoleUniversalIdentifier"] = lambda args: deterministic_uuid(
            "role", args["label"], args["applicationUniversalIdentifier"]
        )
