# Invertir una lista enlazada cambiando sus enlaces.

class Nodo:
    def __init__(self, dato, siguiente=None):
        self.dato = dato
        self.siguiente = siguiente


def invertir(cabeza):
    previo = None
    actual = cabeza
    while actual is not None:
        resto = actual.siguiente
        actual.siguiente = previo
        previo = actual
        actual = resto
    return previo


lista = None
for dato in [5, 4, 3, 2, 1]:
    lista = Nodo(dato, lista)

lista = invertir(lista)

nodo = lista
while nodo is not None:
    print(nodo.dato, end=" ")
    nodo = nodo.siguiente
print()
