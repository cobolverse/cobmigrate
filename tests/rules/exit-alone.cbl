       IDENTIFICATION DIVISION.
       PROGRAM-ID. PROBE.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 A PIC 9 VALUE 2.
       PROCEDURE DIVISION.
       MAIN-PARA.
           PERFORM SHOW-IT
           PERFORM SHOW-TWICE THRU SHOW-TWICE-X
           STOP RUN.
       SHOW-IT.
           DISPLAY A
           EXIT.
       SHOW-TWICE.
           IF A = 3
               EXIT
           ELSE
               DISPLAY A A
           END-IF.
       SHOW-TWICE-X.
           EXIT.
