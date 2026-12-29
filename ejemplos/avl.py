# Árbol AVL: después de cada inserción, una rotación lo mantiene equilibrado.

class Nodo:
    def __init__(self, valor):
        self.valor = valor
        self.altura = 1
        self.izq = None
        self.der = None


def altura(nodo):
    return nodo.altura if nodo else 0


def medir(nodo):
    nodo.altura = 1 + max(altura(nodo.izq), altura(nodo.der))


def rotar_derecha(nodo):
    sube = nodo.izq
    nodo.izq = sube.der
    sube.der = nodo
    medir(nodo)
    medir(sube)
    return sube


def rotar_izquierda(nodo):
    sube = nodo.der
    nodo.der = sube.izq
    sube.izq = nodo
    medir(nodo)
    medir(sube)
    return sube


def insertar(nodo, valor):
    if nodo is None:
        return Nodo(valor)
    if valor < nodo.valor:
        nodo.izq = insertar(nodo.izq, valor)
    else:
        nodo.der = insertar(nodo.der, valor)
    medir(nodo)
    factor = altura(nodo.izq) - altura(nodo.der)
    if factor > 1:  # pesa más a la izquierda
        if valor > nodo.izq.valor:
            nodo.izq = rotar_izquierda(nodo.izq)
        return rotar_derecha(nodo)
    if factor < -1:  # pesa más a la derecha
        if valor < nodo.der.valor:
            nodo.der = rotar_derecha(nodo.der)
        return rotar_izquierda(nodo)
    return nodo


def construir(valores):
    raiz = None
    for valor in valores:
        raiz = insertar(raiz, valor)
    return raiz


raiz = construir([10, 20, 30, 40, 50, 25])
print("Raíz:", raiz.valor, "con altura", raiz.altura)
