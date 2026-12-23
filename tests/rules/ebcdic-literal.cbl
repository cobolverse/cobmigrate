       IDENTIFICATION DIVISION.
       PROGRAM-ID. PROBE.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 A PIC X(3) VALUE "a".
       PROCEDURE DIVISION.
       MAIN-PARA.
           IF A(2:1) = X"40"
               DISPLAY "blank"
           ELSE
               DISPLAY "not blank"
           END-IF
           MOVE X"F1F2F3" TO A
           IF A IS NUMERIC
               DISPLAY A
           ELSE
               DISPLAY "not digits"
           END-IF
           STOP RUN.
