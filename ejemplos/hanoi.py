# Torres de Hanoi: mover n discos resolviendo dos problemas más pequeños.

def hanoi(n, origen, destino, auxiliar):
    if n == 0:
        return
    hanoi(n - 1, origen, auxiliar, destino)
    torres[destino].append(torres[origen].pop())
    hanoi(n - 1, auxiliar, destino, origen)


def resolver(n):
    torres["A"] = list(range(n, 0, -1))
    hanoi(n, "A", "C", "B")


torres = {"A": [], "B": [], "C": []}
resolver(3)
print(torres)
