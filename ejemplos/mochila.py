# Mochila 0/1 con programación dinámica.
# tabla[i][w] = mayor valor usando los primeros i objetos con capacidad w.

def mochila(pesos, valores, capacidad):
    n = len(pesos)
    tabla = [[0] * (capacidad + 1) for _ in range(n + 1)]
    for i in range(1, n + 1):
        for w in range(capacidad + 1):
            tabla[i][w] = tabla[i - 1][w]
            if pesos[i - 1] <= w:
                con_objeto = valores[i - 1] + tabla[i - 1][w - pesos[i - 1]]
                if con_objeto > tabla[i][w]:
                    tabla[i][w] = con_objeto
    return tabla[n][capacidad]


pesos = [1, 3, 4, 5]
valores = [1, 4, 5, 7]
print("Valor máximo:", mochila(pesos, valores, 7))
