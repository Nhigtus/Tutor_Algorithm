# Subsecuencia común más larga (LCS) con programación dinámica.

def lcs(a, b):
    tabla = [[0] * (len(b) + 1) for _ in range(len(a) + 1)]
    for i in range(1, len(a) + 1):
        for j in range(1, len(b) + 1):
            if a[i - 1] == b[j - 1]:
                tabla[i][j] = tabla[i - 1][j - 1] + 1
            else:
                tabla[i][j] = max(tabla[i - 1][j], tabla[i][j - 1])
    # Se reconstruye la respuesta caminando hacia atrás.
    i, j = len(a), len(b)
    respuesta = ""
    while i > 0 and j > 0:
        if a[i - 1] == b[j - 1]:
            respuesta = a[i - 1] + respuesta
            i -= 1
            j -= 1
        elif tabla[i - 1][j] >= tabla[i][j - 1]:
            i -= 1
        else:
            j -= 1
    return respuesta


print("Subsecuencia:", lcs("CAMINO", "CANINO"))
