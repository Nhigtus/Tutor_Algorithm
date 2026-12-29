# Torres de Hanoi: mover n discos resolviendo dos problemas más pequeños.

def hanoi(n, origen, destino, auxiliar):
    if n == 0:
        return
    hanoi(n - 1, origen, auxiliar, destino)
    torres[destino].append(torres[origen].pop())
    hanoi(n - 1, auxiliar, destino, origen)


torres = {"A": [3, 2, 1], "B": [], "C": []}
hanoi(3, "A", "C", "B")
print(torres)
