# Motor de Tutor_Algorithm: ejecuta el algoritmo y anota cada paso.
#
# Lo lanza la app con el Python del computador. Recibe en M el código y los
# límites, y escribe por la salida original una línea JSON por mensaje:
#   {"t":"batch", "v":[valores nuevos], "f":[marcos nuevos], "s":[pasos], "o":"salida nueva"}
#   {"t":"input", "p":"texto"}      la app responde con una línea JSON
#   {"t":"error", "c":clase, "m":mensaje, "l":línea}
#   {"t":"end", "r":"ok" | "error" | "limit"}
# Valores y marcos se envían una sola vez; los pasos los citan por número.
import collections
import json
import os
import re
import sys
import time
import types

ARCHIVO = "<algoritmo>"
MAX_PASOS = M.get("max_steps", 20000)
MAX_BYTES = 80_000_000
MAX_SALIDA = 1_000_000
MAX_ITEMS = 200
MAX_NODOS = 3000
LINEA, LLAMADA, RETORNO, FIN = 0, 1, 2, 3
OCULTOS = (types.ModuleType, types.FunctionType, types.BuiltinFunctionType, type)

canal = os.fdopen(os.dup(1), "w", encoding="utf-8", newline="\n")
entrada = sys.stdin


def enviar(texto):
    canal.write(texto + "\n")
    canal.flush()


class Codificador:
    """Convierte objetos de Python en datos simples, con límites de tamaño."""

    def __init__(self):
        self.ids = {}
        self.vivos = []  # evita que Python reutilice el id de un objeto borrado

    def numero(self, obj):
        clave = id(obj)
        if clave not in self.ids:
            self.ids[clave] = len(self.ids) + 1
            self.vivos.append(obj)
        return self.ids[clave]

    def codificar(self, obj):
        self.nodos = 0
        return self._cod(obj, 0, set())

    def _cod(self, o, prof, abiertos):
        self.nodos += 1
        if self.nodos > MAX_NODOS or prof > 40:
            return {"k": "a", "v": "…"}
        if o is None or o is True or o is False:
            return {"k": "a", "v": repr(o)}
        tipo = type(o)
        if tipo in (int, float):
            try:
                texto = repr(o)
            except ValueError:
                texto = "(número enorme)"
            if len(texto) > 60:
                texto = texto[:28] + "…" + texto[-28:]
            return {"k": "n", "v": texto}
        if isinstance(o, str):
            return {"k": "s", "v": o[:300]}
        if id(o) in abiertos:
            return {"k": "r", "id": self.numero(o)}
        abiertos = abiertos | {id(o)}
        if hasattr(o, "tolist") and hasattr(o, "shape"):  # numpy
            return self._cod(o.tolist(), prof, abiertos)
        if isinstance(o, (list, tuple, set, frozenset, collections.deque)):
            items = o
            if isinstance(o, (set, frozenset)):
                try:
                    items = sorted(o)
                except Exception:
                    items = sorted(o, key=repr)
            datos = []
            for x in items:
                if len(datos) >= MAX_ITEMS:
                    break
                datos.append(self._cod(x, prof + 1, abiertos))
            clase = next(n for t, n in (
                (list, "list"), (tuple, "tuple"), (collections.deque, "deque"),
                (frozenset, "set"), (set, "set")) if isinstance(o, t))
            return {"k": "q", "t": clase, "len": len(o), "i": datos}
        if isinstance(o, dict):
            datos = []
            for k, v in o.items():
                if len(datos) >= MAX_ITEMS:
                    break
                datos.append([self._cod(k, prof + 1, abiertos), self._cod(v, prof + 1, abiertos)])
            return {"k": "m", "len": len(o), "i": datos}
        if isinstance(o, OCULTOS):
            return {"k": "x", "v": getattr(o, "__name__", "objeto")}
        campos = None
        if tipo.__module__ == "__main__":
            campos = dict(getattr(o, "__dict__", {}))
            for c in tipo.__mro__:
                ranuras = c.__dict__.get("__slots__", ())
                for s in (ranuras,) if isinstance(ranuras, str) else ranuras:
                    if hasattr(o, s):
                        campos[s] = getattr(o, s)
        if campos is not None:
            return {"k": "o", "c": tipo.__name__, "id": self.numero(o),
                    "f": [[str(n), self._cod(v, prof + 1, abiertos)]
                          for n, v in list(campos.items())[:30]]}
        try:
            texto = re.sub(r" at 0x[0-9a-fA-F]+", "", repr(o))[:120]
        except Exception:
            texto = "<" + tipo.__name__ + ">"
        return {"k": "x", "v": texto}


class Registro:
    """Acumula pasos y los envía por tandas."""

    def __init__(self):
        self.cod = Codificador()
        self.tabla_valores, self.tabla_marcos = {}, {}
        self.valores, self.marcos, self.pasos, self.salida = [], [], [], []
        self.total = self.bytes = self.largo_salida = 0
        self.ultimo_envio = time.monotonic()

    def _internar(self, tabla, nuevos, texto):
        n = tabla.get(texto)
        if n is None:
            n = tabla[texto] = len(tabla)
            nuevos.append(texto)
            self.bytes += len(texto)
        return n

    def valor(self, obj):
        texto = json.dumps(self.cod.codificar(obj), ensure_ascii=True, separators=(",", ":"))
        return self._internar(self.tabla_valores, self.valores, texto)

    def marco(self, nombre, variables, nargs, cache):
        datos = []
        for n, v in list(variables.items()):
            if n.startswith("__") or n.startswith(".") or isinstance(v, OCULTOS):
                continue
            clave = id(v)
            if clave not in cache:
                cache[clave] = self.valor(v)
            datos.append([n, cache[clave]])
        texto = json.dumps({"n": nombre, "a": nargs, "v": datos}, ensure_ascii=True)
        return self._internar(self.tabla_marcos, self.marcos, texto)

    def paso(self, linea, evento, marcos, extra=-1):
        self.pasos.append([linea, evento, marcos, self.largo_salida, extra])
        self.total += 1
        if len(self.pasos) >= 1000 or time.monotonic() - self.ultimo_envio > 0.2:
            self.vaciar()
        if self.total >= MAX_PASOS or self.bytes > MAX_BYTES:
            terminar("limit")

    def escribir(self, texto):
        if self.largo_salida > MAX_SALIDA:
            return
        dato = texto.encode("utf-8", "replace")
        self.salida.append(dato.decode("utf-8"))
        self.largo_salida += len(dato)

    def vaciar(self):
        if self.pasos or self.salida:
            enviar('{"t":"batch","v":[%s],"f":[%s],"s":%s,"o":%s}' % (
                ",".join(self.valores), ",".join(self.marcos),
                json.dumps(self.pasos, separators=(",", ":")), json.dumps("".join(self.salida))))
            self.valores, self.marcos, self.pasos, self.salida = [], [], [], []
        self.ultimo_envio = time.monotonic()


reg = Registro()


def terminar(razon):
    sys.settrace(None)
    reg.vaciar()
    enviar(json.dumps({"t": "end", "r": razon}))
    os._exit(0)


class Salida:
    encoding = "utf-8"

    def write(self, s):
        reg.escribir(str(s))
        return len(s)

    def flush(self):
        pass

    def isatty(self):
        return False


def leer(prompt=""):
    reg.escribir(str(prompt))
    reg.vaciar()
    enviar(json.dumps({"t": "input", "p": str(prompt)}))
    linea = entrada.readline()
    if not linea:
        raise EOFError("no hay más datos de entrada")
    texto = json.loads(linea)
    reg.escribir(texto + "\n")
    return texto


class EntradaUsuario:
    def readline(self, *_):
        return leer() + "\n"

    def __iter__(self):
        return self

    def __next__(self):
        return self.readline()


def visible(frame):
    c = frame.f_code
    return c.co_filename == ARCHIVO and (c.co_name == "<module>" or not c.co_name.startswith("<"))


def pila(frame):
    cache, marcos = {}, []
    while frame is not None:
        if visible(frame):
            c = frame.f_code
            nombre = "" if c.co_name == "<module>" else c.co_name
            marcos.append(reg.marco(nombre, frame.f_locals, c.co_argcount + c.co_kwonlyargcount, cache))
        frame = frame.f_back
    marcos.reverse()
    return marcos


con_error = None


def rastrear(frame, evento, arg):
    global con_error
    if not visible(frame):
        return None
    modulo = frame.f_code.co_name == "<module>"
    if evento == "call":
        if not modulo and "__qualname__" in frame.f_locals:
            return None  # cuerpo de una clase
        if not modulo:
            reg.paso(frame.f_lineno, LLAMADA, pila(frame))
    elif evento == "line":
        con_error = None
        reg.paso(frame.f_lineno, LINEA, pila(frame))
    elif evento == "exception":
        con_error = frame
    elif evento == "return":
        if con_error is frame:
            con_error = None
        elif not modulo:
            reg.paso(frame.f_lineno, RETORNO, pila(frame), reg.valor(arg))
    return rastrear


def linea_de(exc):
    linea, tb = 0, exc.__traceback__
    while tb is not None:
        if tb.tb_frame.f_code.co_filename == ARCHIVO:
            linea = tb.tb_lineno
        tb = tb.tb_next
    return linea


def principal():
    modulo = types.ModuleType("__main__")
    sys.modules["__main__"] = modulo
    if M.get("dir"):
        try:
            os.chdir(M["dir"])
            sys.path.insert(0, M["dir"])
        except OSError:
            pass
    modulo.__dict__["__file__"] = M.get("file") or ARCHIVO
    sys.argv = [modulo.__dict__["__file__"]]
    sys.stdout = sys.stderr = Salida()
    sys.stdin = EntradaUsuario()
    import builtins
    builtins.input = leer
    razon = "ok"
    try:
        codigo = compile(M["source"], ARCHIVO, "exec")
        sys.settrace(rastrear)
        try:
            exec(codigo, modulo.__dict__)
        finally:
            sys.settrace(None)
    except SystemExit:
        pass
    except BaseException as e:
        razon = "error"
        linea = e.lineno or 0 if isinstance(e, SyntaxError) else linea_de(e)
        mensaje = e.msg if isinstance(e, SyntaxError) else str(e)
        reg.vaciar()
        enviar(json.dumps({"t": "error", "c": type(e).__name__, "m": mensaje[:500], "l": linea}))
    if razon == "ok":
        reg.paso(0, FIN, [reg.marco("", modulo.__dict__, 0, {})])
    terminar(razon)


principal()
