# N reinas con backtracking: probar, avanzar y deshacer.

def es_segura(tablero, fila, col):
    for f in range(fila):
        c = tablero[f].index("R")
        if c == col or abs(c - col) == fila - f:
            return False
    return True


def resolver(tablero, fila):
    if fila == len(tablero):
        return True
    for col in range(len(tablero)):
        if es_segura(tablero, fila, col):
            tablero[fila][col] = "R"
            if resolver(tablero, fila + 1):
                return True
            tablero[fila][col] = "·"  # deshacer
    return False


n = 5
tablero = [["·"] * n for _ in range(n)]
if resolver(tablero, 0):
    for fila in tablero:
        print(" ".join(fila))
else:
    print("No hay solución")
