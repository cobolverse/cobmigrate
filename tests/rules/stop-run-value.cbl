       IDENTIFICATION DIVISION.
       PROGRAM-ID. PROBE.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 CODE-N PIC 9 VALUE 3.
       PROCEDURE DIVISION.
       MAIN-PARA.
           IF CODE-N = 4
               STOP RUN 4
           END-IF
           DISPLAY "done"
           STOP RUN GIVING CODE-N.
