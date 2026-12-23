       IDENTIFICATION DIVISION.
       PROGRAM-ID. PROBE.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 N PIC 9 VALUE 3.
       PROCEDURE DIVISION.
       MAIN-PARA.
           DISPLAY "done"
           IF N = 3
               GOBACK GIVING 5
           ELSE
               GOBACK
           END-IF.
