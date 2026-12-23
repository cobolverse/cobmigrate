       IDENTIFICATION DIVISION.
       PROGRAM-ID. PROBE.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 N PIC 9 VALUE 0.
       PROCEDURE DIVISION.
       MAIN-PARA.
           PERFORM UNTIL EXIT
               ADD 1 TO N
               IF N = 3
                   EXIT PERFORM
               END-IF
           END-PERFORM
           DISPLAY N
           STOP RUN.
