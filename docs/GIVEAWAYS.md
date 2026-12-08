# Tirage vérifiable des giveaways

Schéma *commit-reveal* : personne (pas même l'administrateur du bot) ne peut choisir les gagnants après coup sans que cela se voie.

1. **Lancement** : le bot génère une graine aléatoire de 32 octets et publie dans l'embed son engagement `SHA256(graine)` (hex).
2. **Fin** : la graine est révélée (panel, `/giveaway verify`).
3. **Tirage** déterministe :
   - participants triés par identifiant Discord croissant ;
   - pour le tour `i` (à partir de 0) : `h = SHA256(graine ‖ "nexus-draw" ‖ i en u64 big-endian)` ;
   - `index = u64_big_endian(h[0..8]) mod nombre_de_participants_restants` ;
   - le participant à `index` gagne et est retiré de la liste.
4. **Relance** : même algorithme avec un décalage du compteur `i` de `1 000 000 × (nombre de relances)`, en excluant les gagnants précédents.

Vérification : `SHA256(graine) == engagement` prouve que la graine n'a pas changé ; recalculer le tirage avec la liste des participants (affichée dans le panel) redonne les mêmes gagnants. Le panel effectue ce recalcul automatiquement.
