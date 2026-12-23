       IDENTIFICATION DIVISION.
       PROGRAM-ID. PROBE.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 A PIC 9 VALUE 2.
       PROCEDURE DIVISION.
       MAIN-PARA.
           ALTER SWITCH-PARA TO PROCEED TO SECOND-PARA.
       SWITCH-PARA.
           GO TO FIRST-PARA.
       FIRST-PARA.
           DISPLAY "first".
           STOP RUN.
       SECOND-PARA.
           DISPLAY "second".
           STOP RUN.
