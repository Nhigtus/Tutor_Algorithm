# Cuenta cuántas líneas ejecutan las funciones de un programa, sin guardar nada más.
#
# Lee una orden JSON por línea, {"fuente": código, "tope": máximo}, y responde
# {"n": cuenta}, {"tope": true} o {"error": texto}.
import json
import os
import sys
import threading
import types

ARCHIVO = "<algoritmo>"
canal = os.fdopen(os.dup(1), "w", encoding="utf-8", newline="\n")
ordenes = sys.stdin


def responder(dato):
    canal.write(json.dumps(dato) + "\n")
    canal.flush()


class Nada:
    encoding = "utf-8"

    def write(self, s):
        return len(s)

    def flush(self):
        pass

    def isatty(self):
        return False

    def readline(self, *_):
        return ""

    def __iter__(self):
        return iter(())


def contar(fuente, tope):
    n = 0

    def linea(frame, evento, arg):
        nonlocal n
        if evento == "line":
            n += 1
            if n > tope:
                responder({"tope": True})
                os._exit(0)
        return linea

    def llamada(frame, evento, arg):
        c = frame.f_code
        # El bit 1 falta en el programa principal y en el cuerpo de las clases.
        if c.co_filename == ARCHIVO and c.co_flags & 1 and not c.co_name.startswith("<"):
            return linea
        return None

    modulo = types.ModuleType("__main__")
    sys.modules["__main__"] = modulo
    codigo = compile(fuente, ARCHIVO, "exec")
    sys.settrace(llamada)
    try:
        exec(codigo, modulo.__dict__)
    except SystemExit:
        pass
    finally:
        sys.settrace(None)
    return n


def principal():
    if M.get("dir"):
        try:
            os.chdir(M["dir"])
            sys.path.insert(0, M["dir"])
        except OSError:
            pass
    sys.stdout = sys.stderr = sys.stdin = Nada()
    for texto in ordenes:
        orden = json.loads(texto)
        try:
            responder({"n": contar(orden["fuente"], orden["tope"])})
        except BaseException as e:
            responder({"error": type(e).__name__ + ": " + str(e)[:200]})


# Un algoritmo recursivo con miles de datos necesita más pila que la normal.
sys.setrecursionlimit(12000)
# Cada sistema admite un máximo distinto (en Windows, menos de 256 MB).
for megas in (240, 64, 0):
    try:
        threading.stack_size(megas << 20)
        break
    except (ValueError, RuntimeError):
        pass
hilo = threading.Thread(target=principal)
hilo.start()
hilo.join()
